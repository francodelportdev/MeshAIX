use crate::{Solid, Transform, cuboid};

/// The operation that gives a shape its form.
#[derive(Clone, Debug, PartialEq)]
pub enum Geometry {
    Box { size: [f64; 3] },
}

/// A validated recipe: an operation and where to put its result.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub geometry: Geometry,
    pub transform: Transform,
}

/// Builds the solid described by a shape.
pub fn build_solid(shape: &Shape) -> Solid {
    let mut solid = match shape.geometry {
        Geometry::Box { size } => cuboid(size),
    };
    shape.transform.apply(&mut solid);
    solid
}
