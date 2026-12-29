use std::error::Error;
use std::fmt;

use crate::hollow::{hollow_box, hollow_cylinder};
use crate::profile::{extrude, revolve};
use crate::repeat::{reflect, repeat_along_line, repeat_around_axis};
use crate::round::{align_to_axis, auto_segments, cone, sphere, torus};
use crate::{
    BooleanBackend, BooleanError, ExtrudeProfile, Geometry, ManifoldBackend, Shape, Solid, cuboid,
};

/// Rounding can leave slivers where nothing should remain, in cubic meters.
const MIN_VOLUME: f64 = 1e-13;

/// Why a valid recipe could not be built, written so an agent can fix it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildError {
    /// Where the problem is, such as `from.tools`.
    pub path: String,
    pub problem: String,
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.problem)
    }
}

impl Error for BuildError {}

/// Builds the solid described by a shape.
pub fn build_solid(shape: &Shape) -> Result<Solid, BuildError> {
    build_shape(shape, "")
}

fn build_shape(shape: &Shape, path: &str) -> Result<Solid, BuildError> {
    let mut solid = build_geometry(&shape.geometry, path)?;
    shape.transform.apply(&mut solid);
    Ok(solid)
}

fn build_geometry(geometry: &Geometry, path: &str) -> Result<Solid, BuildError> {
    let solid = match geometry {
        Geometry::Box { size, hollow: None } => cuboid(*size),
        Geometry::Box {
            size,
            hollow: Some(hollow),
        } => hollow_box(*size, hollow).map_err(|error| failed(path, "wall", &error))?,
        Geometry::Sphere { radius, segments } => sphere(*radius, sides(*segments, *radius)),
        Geometry::Cylinder {
            radius,
            height,
            axis,
            segments,
            hollow,
        } => {
            let sides = sides(*segments, *radius);
            let solid = match hollow {
                None => cone(*radius, *radius, *height, sides),
                Some(hollow) => hollow_cylinder(*radius, *height, sides, hollow)
                    .map_err(|error| failed(path, "wall", &error))?,
            };
            align_to_axis(solid, *axis)
        }
        Geometry::Cone {
            radius,
            top_radius,
            height,
            axis,
            segments,
        } => {
            let sides = sides(*segments, radius.max(*top_radius));
            align_to_axis(cone(*radius, *top_radius, *height, sides), *axis)
        }
        Geometry::Torus {
            radius,
            tube_radius,
            axis,
            segments,
        } => {
            let sides = sides(*segments, radius + tube_radius);
            align_to_axis(torus(*radius, *tube_radius, sides), *axis)
        }
        Geometry::Extrude { profile, height } => extrude_profile(profile, *height),
        Geometry::Revolve { profile, segments } => {
            let radius = profile.points().iter().map(|[x, _]| *x).fold(0.0, f64::max);
            revolve(profile, sides(*segments, radius))
        }
        Geometry::Union { shapes } => join(&build_shapes(shapes, path, "shapes")?, path, "shapes")?,
        Geometry::Intersect { shapes } => {
            let solids = build_shapes(shapes, path, "shapes")?;
            let shared = ManifoldBackend
                .intersect(&solids)
                .map_err(|error| failed(path, "shapes", &error))?;
            let problem = "these shapes share no volume, so nothing is left. \
                           Move them until they all overlap";
            require_volume(shared, path, "shapes", problem)?
        }
        Geometry::Subtract { from, tools } => {
            let base = build_shape(from, &field_path(path, "from"))?;
            let tools = build_shapes(tools, path, "tools")?;
            let rest = ManifoldBackend
                .subtract(&base, &tools)
                .map_err(|error| failed(path, "tools", &error))?;
            let problem = "these shapes remove everything, so nothing is left. \
                           Make them smaller or move them";
            require_volume(rest, path, "tools", problem)?
        }
        Geometry::Mirror { shape, axis } => {
            let solid = build_shape(shape, &field_path(path, "shape"))?;
            let reflection = reflect(&solid, *axis);
            join(&[solid, reflection], path, "shape")?
        }
        Geometry::LinearArray { shape, count, step } => {
            let solid = build_shape(shape, &field_path(path, "shape"))?;
            join(&repeat_along_line(&solid, *count, *step), path, "shape")?
        }
        Geometry::RadialArray {
            shape,
            count,
            radius,
        } => {
            let solid = build_shape(shape, &field_path(path, "shape"))?;
            join(&repeat_around_axis(&solid, *count, *radius), path, "shape")?
        }
    };
    Ok(solid)
}

fn build_shapes(shapes: &[Shape], path: &str, field: &str) -> Result<Vec<Solid>, BuildError> {
    shapes
        .iter()
        .enumerate()
        .map(|(index, shape)| build_shape(shape, &field_path(path, &format!("{field}[{index}]"))))
        .collect()
}

fn join(solids: &[Solid], path: &str, field: &str) -> Result<Solid, BuildError> {
    ManifoldBackend
        .union(solids)
        .map_err(|error| failed(path, field, &error))
}

fn sides(segments: Option<u32>, radius: f64) -> u32 {
    segments.unwrap_or_else(|| auto_segments(radius))
}

fn extrude_profile(profile: &ExtrudeProfile, height: f64) -> Solid {
    match profile {
        ExtrudeProfile::Outline(contour) => extrude(contour, height),
        ExtrudeProfile::Circle { radius, segments } => {
            cone(*radius, *radius, height, sides(*segments, *radius))
        }
        ExtrudeProfile::Rectangle { size: [x, y] } => cuboid([*x, *y, height]),
    }
}

fn require_volume(
    solid: Solid,
    path: &str,
    field: &str,
    problem: &str,
) -> Result<Solid, BuildError> {
    if solid.volume() >= MIN_VOLUME {
        return Ok(solid);
    }
    Err(BuildError {
        path: field_path(path, field),
        problem: problem.to_owned(),
    })
}

fn failed(path: &str, field: &str, error: &BooleanError) -> BuildError {
    BuildError {
        path: field_path(path, field),
        problem: error.to_string(),
    }
}

/// Names a field of a shape that may be inside another one, such as `from.tools`.
pub fn field_path(path: &str, field: &str) -> String {
    if path.is_empty() {
        return field.to_owned();
    }
    format!("{path}.{field}")
}
