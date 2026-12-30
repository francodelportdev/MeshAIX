use crate::texture::flip_uvs;
use crate::{Axis, Solid, Transform};

/// Reflects a solid across the plane through the origin that faces an axis.
pub fn reflect(solid: &Solid, axis: Axis) -> Solid {
    let index = match axis {
        Axis::X => 0,
        Axis::Y => 1,
        Axis::Z => 2,
    };
    let flip = |mut vector: [f64; 3]| {
        vector[index] = 0.0 - vector[index];
        vector
    };
    // A reflection turns triangles inside out, so their corners go in the opposite order.
    Solid {
        positions: solid.positions.iter().copied().map(flip).collect(),
        triangles: solid
            .triangles
            .iter()
            .map(|[a, b, c]| [*a, *c, *b])
            .collect(),
        normals: solid
            .normals
            .iter()
            .map(|[a, b, c]| [*a, *c, *b].map(flip))
            .collect(),
        uvs: flip_uvs(solid, index)
            .iter()
            .map(|[a, b, c]| [*a, *c, *b])
            .collect(),
        facets: solid.facets.clone(),
    }
}

/// Copies a solid along a line. The first copy stays in place.
pub fn repeat_along_line(solid: &Solid, count: u32, step: [f64; 3]) -> Vec<Solid> {
    (0..count)
        .map(|copy| {
            let mut solid = solid.clone();
            Transform {
                position: step.map(|distance| distance * f64::from(copy)),
                ..Transform::default()
            }
            .apply(&mut solid);
            solid
        })
        .collect()
}

/// Moves a solid away from the Z axis, along X, and copies it around that axis.
pub fn repeat_around_axis(solid: &Solid, count: u32, radius: f64) -> Vec<Solid> {
    let mut first = solid.clone();
    Transform {
        position: [radius, 0.0, 0.0],
        ..Transform::default()
    }
    .apply(&mut first);
    (0..count)
        .map(|copy| {
            let mut solid = first.clone();
            Transform {
                rotation: [0.0, 0.0, 360.0 * f64::from(copy) / f64::from(count)],
                ..Transform::default()
            }
            .apply(&mut solid);
            solid
        })
        .collect()
}
