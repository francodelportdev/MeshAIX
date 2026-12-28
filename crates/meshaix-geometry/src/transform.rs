use crate::Solid;

type Matrix = [[f64; 3]; 3];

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
    /// Moves every point of a solid.
    pub fn apply(&self, solid: &mut Solid) {
        let matrix = rotation_matrix(self.rotation);
        for point in &mut solid.positions {
            *point = self.transform_point(&matrix, *point);
        }
    }

    fn transform_point(&self, matrix: &Matrix, point: [f64; 3]) -> [f64; 3] {
        let scaled: [f64; 3] = std::array::from_fn(|axis| point[axis] * self.scale[axis]);
        std::array::from_fn(|axis| {
            let [x, y, z] = matrix[axis];
            x * scaled[0] + y * scaled[1] + z * scaled[2] + self.position[axis]
        })
    }
}

/// Returns exact values for quarter turns, so rotated faces can still coincide.
fn sin_cos_degrees(degrees: f64) -> (f64, f64) {
    let turn = degrees.rem_euclid(360.0);
    if turn == 0.0 {
        return (0.0, 1.0);
    }
    if turn == 90.0 {
        return (1.0, 0.0);
    }
    if turn == 180.0 {
        return (0.0, -1.0);
    }
    if turn == 270.0 {
        return (-1.0, 0.0);
    }
    // The standard library may round differently on each platform, but `libm` does not.
    libm::sincos(turn.to_radians())
}

fn rotation_matrix(rotation: [f64; 3]) -> Matrix {
    let [(sx, cx), (sy, cy), (sz, cz)] = rotation.map(sin_cos_degrees);
    [
        [cy * cz, -cy * sz, sy],
        [cx * sz + sx * sy * cz, cx * cz - sx * sy * sz, -sx * cy],
        [sx * sz - cx * sy * cz, sx * cz + cx * sy * sz, cx * cy],
    ]
}
