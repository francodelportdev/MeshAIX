use meshaix_geometry::{Matrix, rotate, rotation_degrees, rotation_matrix, transpose};
use serde::Serialize;

pub type Point = [f64; 3];

const NANOMETERS: f64 = 1e9;
/// Finer than a nanometer at the end of a part 10 m long.
const ROTATION_STEPS: f64 = 1e9;
const SCALE_STEPS: f64 = 1e12;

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
        Self {
            position: self.apply(inner.position),
            rotation: multiply(&self.rotation, &inner.rotation),
            scale: self.scale * inner.scale,
        }
    }

    /// Finds the own degrees and scale that a part needs in this base to look like `target`.
    ///
    /// Without rounding, a part that comes back to its base would keep a turn of 1e-15 degrees.
    pub fn compensate(&self, target: &Self) -> (Point, f64) {
        let own = multiply(&transpose(&self.rotation), &target.rotation);
        (
            rotation_degrees(&own).map(|angle| round_to(angle, ROTATION_STEPS)),
            round_to(target.scale / self.scale, SCALE_STEPS),
        )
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

fn multiply(first: &Matrix, second: &Matrix) -> Matrix {
    transpose(&transpose(second).map(|column| rotate(first, column)))
}

pub fn add(a: Point, b: Point) -> Point {
    std::array::from_fn(|axis| a[axis] + b[axis])
}

pub fn subtract(a: Point, b: Point) -> Point {
    std::array::from_fn(|axis| a[axis] - b[axis])
}

/// Removes rounding errors such as 0.7000000000000001.
pub fn round_to_nanometers(value: f64) -> f64 {
    round_to(value, NANOMETERS)
}

/// Rounds to a fraction of a unit. Adding zero turns -0 into 0.
pub fn round_to(value: f64, steps: f64) -> f64 {
    (value * steps).round() / steps + 0.0
}
