use crate::round::{cone, flat_radius};
use crate::{BooleanBackend, BooleanError, Solid, cuboid};

/// Which ends of a hollow shape have no wall.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opening {
    Top,
    Bottom,
    Both,
    None,
}

/// How to empty a shape. The walls must leave space between them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hollow {
    pub wall: f64,
    pub open: Opening,
}

/// Builds a box with walls of the same thickness.
pub fn hollow_box(
    backend: &impl BooleanBackend,
    size: [f64; 3],
    hollow: &Hollow,
) -> Result<Solid, BooleanError> {
    let [x, y, height] = size;
    let gap = 2.0 * hollow.wall;
    empty(backend, &cuboid(size), height, hollow, |inner_height| {
        cuboid([x - gap, y - gap, inner_height])
    })
}

/// Builds a cylinder along Z with walls of the same thickness.
pub fn hollow_cylinder(
    backend: &impl BooleanBackend,
    radius: f64,
    height: f64,
    sides: u32,
    hollow: &Hollow,
) -> Result<Solid, BooleanError> {
    // Measured on the flat sides, or a prism with few sides would get thinner walls.
    let inner_radius = radius * (1.0 - hollow.wall / flat_radius(radius, sides));
    let outer = cone(radius, radius, height, sides);
    empty(backend, &outer, height, hollow, |inner_height| {
        cone(inner_radius, inner_radius, inner_height, sides)
    })
}

fn empty(
    backend: &impl BooleanBackend,
    outer: &Solid,
    height: f64,
    hollow: &Hollow,
    build_inner: impl Fn(f64) -> Solid,
) -> Result<Solid, BooleanError> {
    let Hollow { wall, open } = *hollow;
    // An open end is cut past the surface, so no thin skin is left.
    let reach = |is_open: bool| height / 2.0 + if is_open { wall } else { -wall };
    let top = reach(matches!(open, Opening::Top | Opening::Both));
    let bottom = -reach(matches!(open, Opening::Bottom | Opening::Both));

    let mut inner = build_inner(top - bottom);
    for point in &mut inner.positions {
        point[2] += (top + bottom) / 2.0;
    }
    backend.subtract(outer, &[inner])
}
