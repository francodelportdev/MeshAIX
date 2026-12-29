use std::error::Error;
use std::fmt;
use std::time::{Duration, Instant};

use crate::hollow::{hollow_box, hollow_cylinder};
use crate::limits::{MAX_TIME, MAX_TRIANGLES, find_excess};
use crate::profile::{extrude, revolve};
use crate::repeat::{reflect, repeat_along_line, repeat_around_axis};
use crate::round::{align_to_axis, auto_segments, cone, sphere, torus};
use crate::{
    BooleanBackend, BooleanError, Cancellation, ExtrudeProfile, Geometry, ManifoldBackend, Shape,
    Solid, cuboid,
};

/// Rounding can leave slivers where nothing should remain, in cubic meters.
const MIN_VOLUME: f64 = 1e-13;

/// Why a valid recipe could not be built, written so an agent can fix it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildError {
    /// Where the problem is, such as `from.tools`. Empty for the whole recipe.
    pub path: String,
    pub problem: String,
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !self.path.is_empty() {
            write!(f, "{}: ", self.path)?;
        }
        write!(f, "{}", self.problem)
    }
}

impl Error for BuildError {}

/// When to stop building a shape before it is ready.
#[derive(Clone, Debug)]
pub struct BuildLimits {
    pub time: Duration,
    pub cancellation: Cancellation,
}

impl Default for BuildLimits {
    fn default() -> Self {
        Self {
            time: MAX_TIME,
            cancellation: Cancellation::default(),
        }
    }
}

/// Builds the solid described by a shape, within the limits of a part.
pub fn build_solid(shape: &Shape) -> Result<Solid, BuildError> {
    build_solid_within(shape, &BuildLimits::default())
}

/// Builds a solid like `build_solid`, with another time limit or a way to cancel it.
pub fn build_solid_within(shape: &Shape, limits: &BuildLimits) -> Result<Solid, BuildError> {
    if let Some(problem) = find_excess(shape) {
        return Err(BuildError {
            path: String::new(),
            problem,
        });
    }
    let backend =
        ManifoldBackend::with_limits(limits.time, &limits.cancellation).map_err(|error| {
            BuildError {
                path: String::new(),
                problem: format!("could not start the engine: {error}"),
            }
        })?;
    let builder = Builder {
        backend,
        start: Instant::now(),
        time_limit: limits.time,
    };
    builder.build_shape(shape, "")
}

/// Builds the shapes of one part, which share the time limit.
struct Builder {
    backend: ManifoldBackend,
    start: Instant,
    time_limit: Duration,
}

impl Builder {
    fn build_shape(&self, shape: &Shape, path: &str) -> Result<Solid, BuildError> {
        let mut solid = self.build_geometry(&shape.geometry, path)?;
        if solid.triangles.len() > MAX_TRIANGLES {
            return Err(too_many_triangles(solid.triangles.len(), path));
        }
        shape.transform.apply(&mut solid);
        Ok(solid)
    }

    fn build_geometry(&self, geometry: &Geometry, path: &str) -> Result<Solid, BuildError> {
        let solid = match geometry {
            Geometry::Box { size, hollow: None } => cuboid(*size),
            Geometry::Box {
                size,
                hollow: Some(hollow),
            } => hollow_box(&self.backend, *size, hollow)
                .map_err(|error| self.failed(path, "wall", &error))?,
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
                    Some(hollow) => hollow_cylinder(&self.backend, *radius, *height, sides, hollow)
                        .map_err(|error| self.failed(path, "wall", &error))?,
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
            Geometry::Union { shapes } => {
                self.join(&self.build_shapes(shapes, path, "shapes")?, path, "shapes")?
            }
            Geometry::Intersect { shapes } => {
                let solids = self.build_shapes(shapes, path, "shapes")?;
                check_triangles(count_triangles(&solids), path, "shapes")?;
                let shared = self
                    .backend
                    .intersect(&solids)
                    .map_err(|error| self.failed(path, "shapes", &error))?;
                let problem = "these shapes share no volume, so nothing is left. \
                               Move them until they all overlap";
                require_volume(shared, path, "shapes", problem)?
            }
            Geometry::Subtract { from, tools } => {
                let base = self.build_shape(from, &field_path(path, "from"))?;
                let tools = self.build_shapes(tools, path, "tools")?;
                check_triangles(count_triangles(&tools), path, "tools")?;
                let rest = self
                    .backend
                    .subtract(&base, &tools)
                    .map_err(|error| self.failed(path, "tools", &error))?;
                let problem = "these shapes remove everything, so nothing is left. \
                               Make them smaller or move them";
                require_volume(rest, path, "tools", problem)?
            }
            Geometry::Mirror { shape, axis } => {
                let solid = self.build_shape(shape, &field_path(path, "shape"))?;
                let reflection = reflect(&solid, *axis);
                self.join(&[solid, reflection], path, "shape")?
            }
            Geometry::LinearArray { shape, count, step } => {
                let solid = self.build_repeated(shape, *count, path)?;
                self.join(&repeat_along_line(&solid, *count, *step), path, "shape")?
            }
            Geometry::RadialArray {
                shape,
                count,
                radius,
            } => {
                let solid = self.build_repeated(shape, *count, path)?;
                self.join(&repeat_around_axis(&solid, *count, *radius), path, "shape")?
            }
        };
        Ok(solid)
    }

    /// Builds a shape that will be copied, checking the total before using memory for the copies.
    fn build_repeated(&self, shape: &Shape, count: u32, path: &str) -> Result<Solid, BuildError> {
        let solid = self.build_shape(shape, &field_path(path, "shape"))?;
        check_triangles(solid.triangles.len() * count as usize, path, "shape")?;
        Ok(solid)
    }

    fn build_shapes(
        &self,
        shapes: &[Shape],
        path: &str,
        field: &str,
    ) -> Result<Vec<Solid>, BuildError> {
        shapes
            .iter()
            .enumerate()
            .map(|(index, shape)| {
                self.build_shape(shape, &field_path(path, &format!("{field}[{index}]")))
            })
            .collect()
    }

    fn join(&self, solids: &[Solid], path: &str, field: &str) -> Result<Solid, BuildError> {
        check_triangles(count_triangles(solids), path, field)?;
        self.backend
            .union(solids)
            .map_err(|error| self.failed(path, field, &error))
    }

    fn failed(&self, path: &str, field: &str, error: &BooleanError) -> BuildError {
        let problem = match error {
            BooleanError::TimedOut => format!(
                "stopped after {:.1} s, and the limit for a part is {} s. \
                 Use fewer shapes or copies, or lower segments",
                self.start.elapsed().as_secs_f64(),
                self.time_limit.as_secs_f64(),
            ),
            _ => error.to_string(),
        };
        BuildError {
            path: field_path(path, field),
            problem,
        }
    }
}

fn count_triangles(solids: &[Solid]) -> usize {
    solids.iter().map(|solid| solid.triangles.len()).sum()
}

/// Checks shapes before combining them, because the work grows with their triangles.
fn check_triangles(triangles: usize, path: &str, field: &str) -> Result<(), BuildError> {
    if triangles > MAX_TRIANGLES {
        return Err(too_many_triangles(triangles, &field_path(path, field)));
    }
    Ok(())
}

fn too_many_triangles(triangles: usize, path: &str) -> BuildError {
    BuildError {
        path: path.to_owned(),
        problem: format!(
            "{triangles} triangles in total, and the limit for a part is {MAX_TRIANGLES}. \
             Use fewer shapes or copies, lower segments, or simpler profiles"
        ),
    }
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

/// Names a field of a shape that may be inside another one, such as `from.tools`.
pub fn field_path(path: &str, field: &str) -> String {
    if path.is_empty() {
        return field.to_owned();
    }
    format!("{path}.{field}")
}
