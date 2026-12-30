use meshaix_geometry::{Matrix, rotate, rotation_degrees, rotation_matrix, transpose};
use serde::Serialize;

pub type Point = [f64; 3];

const NANOMETERS: f64 = 1e9;

/// Where the coordinates of a recipe end up: scaled, turned and moved, in that order.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub position: Point,
    pub rotation: Matrix,
    pub scale: f64,
}

impl Frame {
    /// The coordinates of the model.
    pub fn model() -> Self {
        Self {
            position: [0.0; 3],
            rotation: rotation_matrix([0.0; 3]),
            scale: 1.0,
        }
    }

    /// Turns a point of the recipe into a point of the model.
    pub fn apply(&self, point: Point) -> Point {
        add(self.position, self.apply_direction(point))
    }

    /// Turns a point of the model into a point of the recipe.
    pub fn undo(&self, point: Point) -> Point {
        self.undo_direction(subtract(point, self.position))
    }

    /// Like `undo`, for a distance instead of a point.
    pub fn undo_direction(&self, distance: Point) -> Point {
        rotate(&transpose(&self.rotation), distance).map(|value| value / self.scale)
    }

    /// Finds the frame of a part from its frame inside this one.
    pub fn join(&self, inner: &Self) -> Self {
        let columns = transpose(&inner.rotation).map(|column| rotate(&self.rotation, column));
        Self {
            position: self.apply(inner.position),
            rotation: transpose(&columns),
            scale: self.scale * inner.scale,
        }
    }

    /// Writes the frame as numbers for a person or the viewer.
    pub fn pose(&self) -> Pose {
        Pose {
            position: self.position.map(round_to_nanometers),
            rotation: rotation_degrees(&self.rotation),
            scale: self.scale,
        }
    }

    fn apply_direction(&self, distance: Point) -> Point {
        rotate(&self.rotation, distance.map(|value| value * self.scale))
    }
}

/// Where a part is in the model, with everything its bases do to it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Pose {
    /// Where the origin of the recipe is, in meters.
    pub position: Point,
    /// Degrees around each axis, equivalent to `THREE.Euler` with order `XYZ`.
    pub rotation: Point,
    /// 1 is the size of the recipe.
    pub scale: f64,
}

pub fn add(a: Point, b: Point) -> Point {
    std::array::from_fn(|axis| a[axis] + b[axis])
}

pub fn subtract(a: Point, b: Point) -> Point {
    std::array::from_fn(|axis| a[axis] - b[axis])
}

/// Removes rounding errors such as 0.7000000000000001. Adding zero turns -0 into 0.
pub fn round_to_nanometers(value: f64) -> f64 {
    (value * NANOMETERS).round() / NANOMETERS + 0.0
}
