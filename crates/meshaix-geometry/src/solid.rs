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

/// A shape without display data, in meters and with Z up.
///
/// Triangles share vertices and run counterclockwise seen from outside.
#[derive(Clone, Debug, PartialEq)]
pub struct Solid {
    pub positions: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
}

/// Builds a box of the given size centered at the origin.
pub fn cuboid(size: [f64; 3]) -> Solid {
    let [x, y, z] = size.map(|length| length / 2.0);
    Solid {
        positions: vec![
            [-x, -y, -z],
            [x, -y, -z],
            [x, y, -z],
            [-x, y, -z],
            [-x, -y, z],
            [x, -y, z],
            [x, y, z],
            [-x, y, z],
        ],
        triangles: CUBOID_TRIANGLES.to_vec(),
    }
}

impl Solid {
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
