use crate::Solid;
use crate::trigonometry::sin_cos_degrees;
use crate::vector::{Vector, dot, normalize};

/// A turn, as rows.
pub type Matrix = [[f64; 3]; 3];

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
    ///
    /// The texture goes along, because shapes already measure it with every scale around them.
    pub fn apply(&self, solid: &mut Solid) {
        let matrix = rotation_matrix(self.rotation);
        for point in &mut solid.positions {
            *point = self.transform_point(&matrix, *point);
        }
        for normals in &mut solid.normals {
            *normals = normals.map(|normal| self.transform_normal(&matrix, normal));
        }
    }

    /// The scale and then the turn, without the position.
    pub fn matrix(&self) -> Matrix {
        rotation_matrix(self.rotation)
            .map(|row| std::array::from_fn(|axis| row[axis] * self.scale[axis]))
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

/// Turns a vector.
pub fn rotate(matrix: &Matrix, vector: Vector) -> Vector {
    matrix.map(|[x, y, z]| x * vector[0] + y * vector[1] + z * vector[2])
}

/// Joins two turns or scales. The second one is applied first.
pub fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
    let columns = transpose(b);
    a.map(|row| columns.map(|column| dot(row, column)))
}

/// Builds the turn of `THREE.Euler` with order `XYZ`, from degrees.
pub fn rotation_matrix(rotation: [f64; 3]) -> Matrix {
    let [(sx, cx), (sy, cy), (sz, cz)] = rotation.map(sin_cos_degrees);
    [
        [cy * cz, -cy * sz, sy],
        [cx * sz + sx * sy * cz, cx * cz - sx * sy * sz, -sx * cy],
        [sx * sz - cx * sy * cz, sx * cz + cx * sy * sz, cx * cy],
    ]
}

/// Swaps rows and columns, which undoes a turn.
pub fn transpose(matrix: &Matrix) -> Matrix {
    std::array::from_fn(|row| std::array::from_fn(|column| matrix[column][row]))
}

/// Finds the degrees that give a turn, the opposite of `rotation_matrix`.
pub fn rotation_degrees(matrix: &Matrix) -> [f64; 3] {
    let [[a, b, sin_y], [d, e, f], [g, h, i]] = *matrix;
    let x = libm::atan2(-f, i);
    let y = libm::atan2(sin_y, libm::hypot(a, b));
    // Undoing X first keeps the result exact when Y is close to a quarter turn.
    let (sin_x, cos_x) = libm::sincos(x);
    let z = libm::atan2(cos_x * d + sin_x * g, cos_x * e + sin_x * h);
    // Adding zero turns -0 into 0.
    [x, y, z].map(|angle| angle.to_degrees() + 0.0)
}

#[cfg(test)]
mod tests {
    use super::{rotation_degrees, rotation_matrix};

    #[test]
    fn finds_degrees_that_give_the_same_turn() {
        let angles = [-170.0, -90.0, -89.999_999_9, -30.0, 0.0, 45.0, 90.0, 180.0];
        for x in angles {
            for y in angles {
                for z in angles {
                    let matrix = rotation_matrix([x, y, z]);
                    let again = rotation_matrix(rotation_degrees(&matrix));
                    for (value, other) in matrix.iter().flatten().zip(again.iter().flatten()) {
                        assert!((value - other).abs() < 1e-14, "{x} {y} {z}");
                    }
                }
            }
        }
    }
}
