use crate::vector::{Vector, face_normal};

const CUBOID_TRIANGLES: [[u32; 3]; 12] = [
    [0, 2, 1],
    [0, 3, 2],
    [4, 5, 6],
    [4, 6, 7],
    [0, 1, 5],
    [0, 5, 4],
    [1, 2, 6],
    [1, 6, 5],
    [2, 3, 7],
    [2, 7, 6],
    [3, 0, 4],
    [3, 4, 7],
];

/// A closed shape in meters and with Z up.
///
/// Triangles share vertices and run counterclockwise seen from outside.
#[derive(Clone, Debug, PartialEq)]
pub struct Solid {
    pub positions: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
    /// The direction the surface faces at each corner of each triangle.
    ///
    /// Corners with the same direction look smooth, and different ones look sharp.
    pub normals: Vec<[Vector; 3]>,
    /// The flat face each triangle belongs to. Cuts keep it, so they can find the original.
    pub facets: Vec<u32>,
}

/// The straight box that contains a shape, in meters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

impl Bounds {
    /// Finds the limits of some points, of which there must be one or more.
    pub fn around(points: impl IntoIterator<Item = [f64; 3]>) -> Self {
        let empty = Self {
            min: [f64::INFINITY; 3],
            max: [f64::NEG_INFINITY; 3],
        };
        points.into_iter().fold(empty, |bounds, point| Self {
            min: std::array::from_fn(|axis| bounds.min[axis].min(point[axis])),
            max: std::array::from_fn(|axis| bounds.max[axis].max(point[axis])),
        })
    }
}

/// Builds a box of the given size centered at the origin.
pub fn cuboid(size: [f64; 3]) -> Solid {
    let [x, y, z] = size.map(|length| length / 2.0);
    Solid::flat(
        vec![
            [-x, -y, -z],
            [x, -y, -z],
            [x, y, -z],
            [-x, y, -z],
            [-x, -y, z],
            [x, -y, z],
            [x, y, z],
            [-x, y, z],
        ],
        CUBOID_TRIANGLES.to_vec(),
        (0..12).map(|triangle| triangle / 2).collect(),
    )
}

impl Solid {
    /// Creates a solid where every triangle looks flat.
    pub fn flat(positions: Vec<Vector>, triangles: Vec<[u32; 3]>, facets: Vec<u32>) -> Self {
        let normals = triangles
            .iter()
            .map(|triangle| [face_normal(triangle.map(|index| positions[index as usize])); 3])
            .collect();
        Self {
            positions,
            triangles,
            normals,
            facets,
        }
    }

    /// The limits on every axis.
    pub fn bounds(&self) -> Bounds {
        Bounds::around(self.positions.iter().copied())
    }

    /// The space inside, in cubic meters.
    pub fn volume(&self) -> f64 {
        let Some(origin) = self.positions.first() else {
            return 0.0;
        };
        // Measured from the shape itself, because rounding grows with the distance.
        let from_origin = |index: u32| -> [f64; 3] {
            std::array::from_fn(|axis| self.positions[index as usize][axis] - origin[axis])
        };
        self.triangles
            .iter()
            .map(|triangle| {
                let [a, b, c] = triangle.map(from_origin);
                (a[0] * (b[1] * c[2] - b[2] * c[1])
                    + a[1] * (b[2] * c[0] - b[0] * c[2])
                    + a[2] * (b[0] * c[1] - b[1] * c[0]))
                    / 6.0
            })
            .sum()
    }
}
