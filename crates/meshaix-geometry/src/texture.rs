use std::collections::HashMap;

use crate::transform::{Matrix, multiply};
use crate::vector::{Vector, cross, dot, normalize, subtract};
use crate::{Axis, Solid, Transform};

/// Texture coordinates. One unit is one meter of surface.
pub type Uv = [f64; 2];

/// A face that tilts less than about 2 degrees from the floor counts as horizontal.
const MIN_HORIZONTAL: f64 = 0.999;
/// Cuts leave rounding differences between points that are the same.
const STEPS_PER_METER: f64 = 1e6;
/// Below this, the back is too close to the axis of a turn to put a seam there.
const MIN_BACK: f64 = 0.5;

/// Lays a flat face on the texture without stretching it, upright and readable from outside.
pub fn planar_uv(point: Vector, normal: Vector) -> Uv {
    let up = if normal[2].abs() > MIN_HORIZONTAL {
        [0.0, 1.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let right = normalize(cross(up, normal));
    [dot(point, right), dot(point, cross(normal, right))]
}

/// How the shapes around a shape stretch and turn it, so its texture keeps its real size.
#[derive(Clone, Copy, Debug)]
pub struct Surroundings(Matrix);

impl Surroundings {
    pub fn none() -> Self {
        Self([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]])
    }

    /// Adds the scale and the turn of a shape.
    pub fn within(&self, transform: &Transform) -> Self {
        Self(multiply(&self.0, &transform.matrix()))
    }

    /// The same place seen in a mirror that swaps front and back.
    pub fn with_front_as_back(&self) -> Self {
        Self(self.0.map(|[x, y, z]| [x, -y, z]))
    }

    /// How to fit a texture on a shape built along Z and then aligned to an axis.
    pub fn fit(&self, axis: Axis) -> TextureFit {
        // The same swaps as `align_to_axis`.
        let columns = self.0.map(|[x, y, z]| match axis {
            Axis::X => [y, z, x],
            Axis::Y => [-x, z, y],
            Axis::Z => [x, y, z],
        });
        let stretch = std::array::from_fn(|column| {
            let [x, y, z] = columns.map(|row| row[column]);
            dot([x, y, z], [x, y, z]).sqrt()
        });
        let toward = |row: [f64; 3], sign: f64| [0, 1].map(|axis| sign * row[axis] / stretch[axis]);
        let back = toward(columns[1], 1.0);
        let is_back_hidden = libm::hypot(back[0], back[1]) >= MIN_BACK;
        TextureFit {
            stretch,
            seam: if is_back_hidden {
                back
            } else {
                toward(columns[2], -1.0)
            },
        }
    }
}

/// How a shape ends up stretched on each axis, and where to hide the seam of its texture.
#[derive(Clone, Copy, Debug)]
pub struct TextureFit {
    pub stretch: Vector,
    /// Direction from the Z axis to the seam.
    pub seam: [f64; 2],
}

impl TextureFit {
    /// The final size of a point of the shape, before turning it.
    pub fn stretched(&self, point: Vector) -> Vector {
        std::array::from_fn(|axis| point[axis] * self.stretch[axis])
    }
}

/// How much of each texture direction runs along an axis, in square meters.
#[derive(Clone, Copy, Default)]
struct Along {
    u: f64,
    v: f64,
    area: f64,
}

/// Flips the texture of a solid that will be reflected across an axis, so it does not read mirrored.
///
/// Each piece of texture flips along the axis, which keeps upright what was upright.
pub fn flip_uvs(solid: &Solid, axis: usize) -> Vec<[Uv; 3]> {
    let charts = find_charts(solid);
    let mut totals = vec![Along::default(); solid.triangles.len()];
    for (triangle, chart) in charts.iter().enumerate() {
        let along = texture_along(solid, triangle, axis);
        let total = &mut totals[*chart];
        total.u += along.u;
        total.v += along.v;
        total.area += along.area;
    }
    solid
        .uvs
        .iter()
        .zip(&charts)
        .map(|(uvs, chart)| {
            let Along { u, v, area } = totals[*chart];
            // The margin decides ties, which rounding would break at random.
            let is_vertical = v > u + area * 1e-6;
            uvs.map(|[u, v]| if is_vertical { [u, -v] } else { [-u, v] })
        })
        .collect()
}

fn texture_along(solid: &Solid, triangle: usize, axis: usize) -> Along {
    let [a, b, c] = solid.triangles[triangle].map(|vertex| solid.positions[vertex as usize]);
    let [first, second] = [subtract(b, a), subtract(c, a)];
    let normal = cross(first, second);
    let double_area = dot(normal, normal).sqrt();
    if double_area == 0.0 {
        return Along::default();
    }
    let [toward_first, toward_second] = [cross(second, normal), cross(normal, first)];
    let uvs = solid.uvs[triangle];
    let along = |direction: usize| {
        let change = |corner: usize| uvs[corner][direction] - uvs[0][direction];
        let slope = change(1) * toward_first[axis] + change(2) * toward_second[axis];
        slope.abs() / double_area / 2.0
    };
    Along {
        u: along(0),
        v: along(1),
        area: double_area / 2.0,
    }
}

/// Groups the triangles whose texture continues from one to the next.
///
/// Gives each triangle the number of one triangle of its group.
fn find_charts(solid: &Solid) -> Vec<usize> {
    let mut parents: Vec<usize> = (0..solid.triangles.len()).collect();
    let mut edges = HashMap::new();
    for (index, (triangle, uvs)) in solid.triangles.iter().zip(&solid.uvs).enumerate() {
        let corner = |corner: usize| {
            let uv = uvs[corner].map(|value| (value * STEPS_PER_METER).round() as i64);
            (triangle[corner], uv)
        };
        for (start, end) in [(0, 1), (1, 2), (2, 0)] {
            let [start, end] = [corner(start), corner(end)];
            let other = *edges
                .entry((start.min(end), start.max(end)))
                .or_insert(index);
            let [root, other] = [index, other].map(|triangle| find_root(&mut parents, triangle));
            parents[root] = other;
        }
    }
    (0..parents.len())
        .map(|triangle| find_root(&mut parents, triangle))
        .collect()
}

fn find_root(parents: &mut [usize], mut triangle: usize) -> usize {
    while parents[triangle] != triangle {
        parents[triangle] = parents[parents[triangle]];
        triangle = parents[triangle];
    }
    triangle
}
