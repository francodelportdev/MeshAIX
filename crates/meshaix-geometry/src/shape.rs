use crate::{Contour, Hollow, Transform};

/// The direction a shape is built along.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Z,
}

/// The flat shape that `extrude` raises.
#[derive(Clone, Debug, PartialEq)]
pub enum ExtrudeProfile {
    Outline(Contour),
    Circle { radius: f64, segments: Option<u32> },
    Rectangle { size: [f64; 2] },
}

/// The operation that gives a shape its form.
///
/// Without `segments`, the engine chooses how many sides a curve has.
#[derive(Clone, Debug, PartialEq)]
pub enum Geometry {
    Box {
        size: [f64; 3],
        hollow: Option<Hollow>,
    },
    Sphere {
        radius: f64,
        segments: Option<u32>,
    },
    Cylinder {
        radius: f64,
        height: f64,
        axis: Axis,
        segments: Option<u32>,
        hollow: Option<Hollow>,
    },
    Cone {
        radius: f64,
        top_radius: f64,
        height: f64,
        axis: Axis,
        segments: Option<u32>,
    },
    Torus {
        radius: f64,
        tube_radius: f64,
        axis: Axis,
        segments: Option<u32>,
    },
    Extrude {
        profile: ExtrudeProfile,
        height: f64,
        axis: Axis,
    },
    /// The outline holds the distance to the axis, never negative, and the height.
    Revolve {
        profile: Contour,
        axis: Axis,
        segments: Option<u32>,
    },
    Union {
        shapes: Vec<Shape>,
    },
    Intersect {
        shapes: Vec<Shape>,
    },
    /// Removes every tool from a shape.
    Subtract {
        from: Box<Shape>,
        tools: Vec<Shape>,
    },
    /// Keeps a shape and adds its reflection.
    Mirror {
        shape: Box<Shape>,
        axis: Axis,
    },
    LinearArray {
        shape: Box<Shape>,
        count: u32,
        step: [f64; 3],
    },
    RadialArray {
        shape: Box<Shape>,
        count: u32,
        radius: f64,
    },
}

/// A validated recipe: an operation and where to put its result.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub geometry: Geometry,
    pub transform: Transform,
}
