use std::time::Duration;

use crate::{Geometry, Shape};

/// The most triangles a part may have, also while it is being built.
pub const MAX_TRIANGLES: usize = 50_000;
/// The most shapes in a part, counting every copy.
pub const MAX_SHAPES: u64 = 256;
/// The most levels of shapes inside shapes.
pub const MAX_LEVELS: u32 = 16;
/// The most points in a profile.
pub const MAX_POINTS: usize = 256;
/// The last net, because the same recipe takes longer on a slower computer.
pub const MAX_TIME: Duration = Duration::from_secs(5);

/// Explains the first limit on shapes that a part exceeds, before building it.
pub fn find_excess(shape: &Shape) -> Option<String> {
    let levels = count_levels(shape);
    if levels > MAX_LEVELS {
        return Some(format!(
            "the part has {levels} levels of shapes inside shapes, and the limit is {MAX_LEVELS}. \
             Put the shapes in one union or subtract instead of nesting them"
        ));
    }
    let shapes = count_shapes(shape);
    if shapes > MAX_SHAPES {
        return Some(format!(
            "the part has {shapes} shapes counting every copy, and the limit is {MAX_SHAPES}. \
             Lower count, or split it into several parts"
        ));
    }
    None
}

fn inner_shapes(geometry: &Geometry) -> Vec<&Shape> {
    match geometry {
        Geometry::Union { shapes } | Geometry::Intersect { shapes } => shapes.iter().collect(),
        Geometry::Subtract { from, tools } => std::iter::once(&**from).chain(tools).collect(),
        Geometry::Mirror { shape, .. }
        | Geometry::LinearArray { shape, .. }
        | Geometry::RadialArray { shape, .. } => vec![shape],
        Geometry::Box { .. }
        | Geometry::Sphere { .. }
        | Geometry::Cylinder { .. }
        | Geometry::Cone { .. }
        | Geometry::Torus { .. }
        | Geometry::Extrude { .. }
        | Geometry::Revolve { .. } => Vec::new(),
    }
}

fn count_levels(shape: &Shape) -> u32 {
    let deepest = inner_shapes(&shape.geometry)
        .into_iter()
        .map(count_levels)
        .max();
    1 + deepest.unwrap_or(0)
}

/// Arrays inside arrays multiply, so the total may not fit in the number.
fn count_shapes(shape: &Shape) -> u64 {
    let copies = match shape.geometry {
        Geometry::Mirror { .. } => 2,
        Geometry::LinearArray { count, .. } | Geometry::RadialArray { count, .. } => count.into(),
        _ => 1,
    };
    let inner = inner_shapes(&shape.geometry)
        .into_iter()
        .map(count_shapes)
        .fold(0, u64::saturating_add);
    inner.max(1).saturating_mul(copies)
}
