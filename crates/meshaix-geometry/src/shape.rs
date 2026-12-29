use crate::round::{align_to_axis, auto_segments, cone, sphere, torus};
use crate::{Solid, Transform, cuboid};

/// The direction a shape is built along.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Z,
}

/// The operation that gives a shape its form.
///
/// Without `segments`, the engine chooses how many sides a curve has.
#[derive(Clone, Debug, PartialEq)]
pub enum Geometry {
    Box {
        size: [f64; 3],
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
}

/// A validated recipe: an operation and where to put its result.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub geometry: Geometry,
    pub transform: Transform,
}

/// Builds the solid described by a shape.
pub fn build_solid(shape: &Shape) -> Solid {
    let mut solid = build_geometry(&shape.geometry);
    shape.transform.apply(&mut solid);
    solid
}

fn build_geometry(geometry: &Geometry) -> Solid {
    let sides = |segments: Option<u32>, radius| segments.unwrap_or_else(|| auto_segments(radius));
    match *geometry {
        Geometry::Box { size } => cuboid(size),
        Geometry::Sphere { radius, segments } => sphere(radius, sides(segments, radius)),
        Geometry::Cylinder {
            radius,
            height,
            axis,
            segments,
        } => align_to_axis(cone(radius, radius, height, sides(segments, radius)), axis),
        Geometry::Cone {
            radius,
            top_radius,
            height,
            axis,
            segments,
        } => {
            let sides = sides(segments, radius.max(top_radius));
            align_to_axis(cone(radius, top_radius, height, sides), axis)
        }
        Geometry::Torus {
            radius,
            tube_radius,
            axis,
            segments,
        } => {
            let sides = sides(segments, radius + tube_radius);
            align_to_axis(torus(radius, tube_radius, sides), axis)
        }
    }
}
