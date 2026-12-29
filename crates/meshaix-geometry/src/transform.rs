use crate::Solid;
use crate::trigonometry::sin_cos_degrees;
use crate::vector::{Vector, normalize};

type Matrix = [[f64; 3]; 3];

const NANOMETERS: f64 = 1e9;
/// Larger differences are real distances, in meters.
const MAX_ROUNDING: f64 = 1e-12;

/// Scale, rotation and position, applied in that order.
#[derive(Clone, Debug, PartialEq)]
pub struct Transform {
    pub scale: [f64; 3],
    /// Degrees around each axis, equivalent to `THREE.Euler` with order `XYZ`.
    pub rotation: [f64; 3],
    pub position: [f64; 3],
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            scale: [1.0; 3],
            rotation: [0.0; 3],
            position: [0.0; 3],
        }
    }
}

impl Transform {
    /// Moves every point of a solid and turns its normals.
    pub fn apply(&self, solid: &mut Solid) {
        let matrix = rotation_matrix(self.rotation);
        for point in &mut solid.positions {
            *point = self.transform_point(&matrix, *point);
        }
        for normals in &mut solid.normals {
            *normals = normals.map(|normal| self.transform_normal(&matrix, normal));
        }
    }

    fn transform_point(&self, matrix: &Matrix, point: Vector) -> Vector {
        let scaled = std::array::from_fn(|axis| point[axis] * self.scale[axis]);
        let rotated = rotate(matrix, scaled);
        std::array::from_fn(|axis| remove_rounding(rotated[axis] + self.position[axis]))
    }

    /// Stretching a surface tilts its normals the other way, so they are divided.
    fn transform_normal(&self, matrix: &Matrix, normal: Vector) -> Vector {
        let scaled = std::array::from_fn(|axis| normal[axis] / self.scale[axis]);
        normalize(rotate(matrix, scaled))
    }
}

/// Moves a value to a whole nanometer when only rounding keeps it apart.
///
/// Without this, faces that should touch leave a gap, and joining them keeps a hidden wall.
fn remove_rounding(value: f64) -> f64 {
    let whole = (value * NANOMETERS).round() / NANOMETERS;
    if (value - whole).abs() <= MAX_ROUNDING {
        return whole;
    }
    value
}

fn rotate(matrix: &Matrix, vector: Vector) -> Vector {
    matrix.map(|[x, y, z]| x * vector[0] + y * vector[1] + z * vector[2])
}

fn rotation_matrix(rotation: [f64; 3]) -> Matrix {
    let [(sx, cx), (sy, cy), (sz, cz)] = rotation.map(sin_cos_degrees);
    [
        [cy * cz, -cy * sz, sy],
        [cx * sz + sx * sy * cz, cx * cz - sx * sy * sz, -sx * cy],
        [sx * sz - cx * sy * cz, sx * cz + cx * sy * sz, cx * cy],
    ]
}
