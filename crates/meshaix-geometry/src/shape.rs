use crate::profile::{extrude, revolve};
use crate::round::{align_to_axis, auto_segments, cone, sphere, torus};
use crate::{Contour, Solid, Transform, cuboid};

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
    Extrude {
        profile: ExtrudeProfile,
        height: f64,
    },
    /// The outline holds the distance to the Z axis, never negative, and the height.
    Revolve {
        profile: Contour,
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

fn sides(segments: Option<u32>, radius: f64) -> u32 {
    segments.unwrap_or_else(|| auto_segments(radius))
}

fn build_geometry(geometry: &Geometry) -> Solid {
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
        Geometry::Extrude {
            ref profile,
            height,
        } => extrude_profile(profile, height),
        Geometry::Revolve {
            ref profile,
            segments,
        } => {
            let radius = profile.points().iter().map(|[x, _]| *x).fold(0.0, f64::max);
            revolve(profile, sides(segments, radius))
        }
    }
}

fn extrude_profile(profile: &ExtrudeProfile, height: f64) -> Solid {
    match *profile {
        ExtrudeProfile::Outline(ref contour) => extrude(contour, height),
        ExtrudeProfile::Circle { radius, segments } => {
            cone(radius, radius, height, sides(segments, radius))
        }
        ExtrudeProfile::Rectangle { size: [x, y] } => cuboid([x, y, height]),
    }
}
