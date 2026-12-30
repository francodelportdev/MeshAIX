use serde_json::Value;

use super::fields::{COORDINATE, Fields, LENGTH, Range};
use super::profile::{read_extrude_profile, read_revolve_profile};
use super::{RecipeError, read_shape_at};
use crate::round::{auto_segments, flat_radius};
use crate::{Axis, Geometry, Hollow, Opening, Shape};

/// How to read one operation, with a valid example for its errors.
pub struct Operation {
    pub name: &'static str,
    pub example: &'static str,
    pub read: fn(&Fields) -> Result<Geometry, RecipeError>,
}

pub const OPERATIONS: [Operation; 13] = [
    Operation {
        name: "box",
        example: r#"{ "op": "box", "size": [0.8, 0.5, 0.4] }"#,
        read: read_box,
    },
    Operation {
        name: "sphere",
        example: r#"{ "op": "sphere", "radius": 0.3 }"#,
        read: read_sphere,
    },
    Operation {
        name: "cylinder",
        example: r#"{ "op": "cylinder", "radius": 0.3, "height": 0.8, "axis": "x" }"#,
        read: read_cylinder,
    },
    Operation {
        name: "cone",
        example: r#"{ "op": "cone", "radius": 0.3, "height": 0.8, "top_radius": 0.1 }"#,
        read: read_cone,
    },
    Operation {
        name: "torus",
        example: r#"{ "op": "torus", "radius": 0.3, "tube_radius": 0.05 }"#,
        read: read_torus,
    },
    Operation {
        name: "extrude",
        example: r#"{ "op": "extrude", "profile": [[0, 0], [0.4, 0], [0, 0.3]], "height": 0.1, "axis": "y" }"#,
        read: read_extrude,
    },
    Operation {
        name: "revolve",
        example: r#"{ "op": "revolve", "profile": [[0, 0], [0.3, 0], [0.2, 0.5], [0, 0.5]] }"#,
        read: read_revolve,
    },
    Operation {
        name: "union",
        example: r#"{ "op": "union", "shapes": [{ "op": "box", "size": [0.4, 0.4, 0.1] }, { "op": "cylinder", "radius": 0.1, "height": 0.5 }] }"#,
        read: read_union,
    },
    Operation {
        name: "intersect",
        example: r#"{ "op": "intersect", "shapes": [{ "op": "box", "size": [0.4, 0.4, 0.4] }, { "op": "sphere", "radius": 0.28 }] }"#,
        read: read_intersect,
    },
    Operation {
        name: "subtract",
        example: r#"{ "op": "subtract", "from": { "op": "box", "size": [0.4, 0.4, 0.4] }, "tools": [{ "op": "cylinder", "radius": 0.1, "height": 0.5 }] }"#,
        read: read_subtract,
    },
    Operation {
        name: "mirror",
        example: r#"{ "op": "mirror", "shape": { "op": "box", "size": [0.1, 0.1, 0.8], "position": [0.3, 0, 0] }, "axis": "x" }"#,
        read: read_mirror,
    },
    Operation {
        name: "linear_array",
        example: r#"{ "op": "linear_array", "shape": { "op": "box", "size": [0.1, 0.1, 0.8] }, "count": 5, "step": [0.2, 0, 0] }"#,
        read: read_linear_array,
    },
    Operation {
        name: "radial_array",
        example: r#"{ "op": "radial_array", "shape": { "op": "box", "size": [0.4, 0.05, 0.05] }, "count": 8, "radius": 0.3 }"#,
        read: read_radial_array,
    },
];

/// A length that may also be zero.
const DISTANCE: Range = Range { min: 0.0, ..LENGTH };

fn read_box(fields: &Fields) -> Result<Geometry, RecipeError> {
    fields.allow_only(&["size", "wall", "open"])?;
    let size = fields.vector("size", LENGTH)?;
    let [width, depth, height] = size;
    let sides = [("size[0]", width), ("size[1]", depth)].map(|(name, length)| Span {
        name,
        length,
        walls: 2,
    });
    Ok(Geometry::Box {
        size,
        hollow: read_hollow(fields, &sides, ("size[2]", height))?,
    })
}

fn read_sphere(fields: &Fields) -> Result<Geometry, RecipeError> {
    fields.allow_only(&["radius", "segments"])?;
    Ok(Geometry::Sphere {
        radius: fields.number("radius", LENGTH)?,
        segments: fields.segments()?,
    })
}

fn read_cylinder(fields: &Fields) -> Result<Geometry, RecipeError> {
    fields.allow_only(&["radius", "height", "axis", "segments", "wall", "open"])?;
    let radius = fields.number("radius", LENGTH)?;
    let height = fields.number("height", LENGTH)?;
    let segments = fields.segments()?;
    let sides = segments.unwrap_or_else(|| auto_segments(radius));
    let across = Span {
        name: "the radius, measured to a flat side,",
        length: flat_radius(radius, sides),
        walls: 1,
    };
    Ok(Geometry::Cylinder {
        radius,
        height,
        axis: fields.axis()?.unwrap_or(Axis::Z),
        segments,
        hollow: read_hollow(fields, &[across], ("height", height))?,
    })
}

fn read_cone(fields: &Fields) -> Result<Geometry, RecipeError> {
    fields.allow_only(&["radius", "height", "top_radius", "axis", "segments"])?;
    Ok(Geometry::Cone {
        radius: fields.number("radius", LENGTH)?,
        top_radius: fields
            .optional_number("top_radius", DISTANCE)?
            .unwrap_or(0.0),
        height: fields.number("height", LENGTH)?,
        axis: fields.axis()?.unwrap_or(Axis::Z),
        segments: fields.segments()?,
    })
}

fn read_torus(fields: &Fields) -> Result<Geometry, RecipeError> {
    fields.allow_only(&["radius", "tube_radius", "axis", "segments"])?;
    let radius = fields.number("radius", LENGTH)?;
    let tube_radius = fields.number("tube_radius", LENGTH)?;
    if tube_radius >= radius {
        return Err(fields.error(
            "tube_radius",
            format!("must be smaller than radius, {radius} m, got {tube_radius}"),
        ));
    }
    Ok(Geometry::Torus {
        radius,
        tube_radius,
        axis: fields.axis()?.unwrap_or(Axis::Z),
        segments: fields.segments()?,
    })
}

fn read_extrude(fields: &Fields) -> Result<Geometry, RecipeError> {
    fields.allow_only(&["profile", "height", "axis", "segments"])?;
    Ok(Geometry::Extrude {
        profile: read_extrude_profile(fields)?,
        height: fields.number("height", LENGTH)?,
        axis: fields.axis()?.unwrap_or(Axis::Z),
    })
}

fn read_revolve(fields: &Fields) -> Result<Geometry, RecipeError> {
    fields.allow_only(&["profile", "axis", "segments"])?;
    Ok(Geometry::Revolve {
        profile: read_revolve_profile(fields)?,
        axis: fields.axis()?.unwrap_or(Axis::Z),
        segments: fields.segments()?,
    })
}

/// A length of a shape and how many walls must fit in it.
struct Span {
    name: &'static str,
    length: f64,
    walls: u32,
}

impl Span {
    /// The thickest wall that still leaves some space inside.
    fn max_wall(&self) -> f64 {
        if self.walls == 0 {
            return f64::INFINITY;
        }
        (self.length - LENGTH.min) / f64::from(self.walls)
    }
}

fn walls_along_height(open: Opening) -> u32 {
    match open {
        Opening::Both => 0,
        Opening::Top | Opening::Bottom => 1,
        Opening::None => 2,
    }
}

/// Reads `wall` and `open`, for a shape with the given width, depth or radius, and height.
fn read_hollow(
    fields: &Fields,
    sides: &[Span],
    (height_name, height): (&'static str, f64),
) -> Result<Option<Hollow>, RecipeError> {
    let open = fields.opening()?;
    let Some(wall) = fields.optional_number("wall", LENGTH)? else {
        if open.is_some() {
            return Err(fields.error("open", "only works together with wall".to_owned()));
        }
        return Ok(None);
    };
    let open = open.unwrap_or(Opening::Top);
    let height = Span {
        name: height_name,
        length: height,
        walls: walls_along_height(open),
    };
    let tightest = sides.iter().fold(&height, |tightest, side| {
        if side.max_wall() < tightest.max_wall() {
            side
        } else {
            tightest
        }
    });
    if wall > tightest.max_wall() {
        return Err(fields.error("wall", describe_thick_wall(tightest, wall)));
    }
    Ok(Some(Hollow { wall, open }))
}

fn describe_thick_wall(span: &Span, wall: f64) -> String {
    let Span { name, length, .. } = span;
    // Whole micrometers hide floating point noise, and rounding down keeps the limit valid.
    let length = (length * 1e6).round() / 1e6;
    let limit = (span.max_wall() * 1e6).floor() / 1e6;
    if limit < LENGTH.min {
        return format!("{name} is {length} m, too short for any wall, got {wall}");
    }
    format!(
        "{name} is {length} m, too short for this wall. \
         The maximum for this shape is {limit} m, got {wall}"
    )
}

fn read_union(fields: &Fields) -> Result<Geometry, RecipeError> {
    fields.allow_only(&["shapes"])?;
    Ok(Geometry::Union {
        shapes: read_shapes(fields, "shapes", 2)?,
    })
}

fn read_intersect(fields: &Fields) -> Result<Geometry, RecipeError> {
    fields.allow_only(&["shapes"])?;
    Ok(Geometry::Intersect {
        shapes: read_shapes(fields, "shapes", 2)?,
    })
}

fn read_mirror(fields: &Fields) -> Result<Geometry, RecipeError> {
    fields.allow_only(&["shape", "axis"])?;
    Ok(Geometry::Mirror {
        shape: read_inner_shape(fields, "shape")?,
        axis: fields
            .axis()?
            .ok_or_else(|| fields.error("axis", "missing field".to_owned()))?,
    })
}

fn read_linear_array(fields: &Fields) -> Result<Geometry, RecipeError> {
    fields.allow_only(&["shape", "count", "step"])?;
    let step = fields.vector("step", COORDINATE)?;
    if step.iter().all(|distance| distance.abs() < LENGTH.min) {
        let min = LENGTH.min;
        return Err(fields.error(
            "step",
            format!("must move each copy at least {min} m along some axis, got {step:?}"),
        ));
    }
    Ok(Geometry::LinearArray {
        shape: read_inner_shape(fields, "shape")?,
        count: fields.count()?,
        step,
    })
}

fn read_radial_array(fields: &Fields) -> Result<Geometry, RecipeError> {
    fields.allow_only(&["shape", "count", "radius"])?;
    Ok(Geometry::RadialArray {
        shape: read_inner_shape(fields, "shape")?,
        count: fields.count()?,
        radius: fields.optional_number("radius", DISTANCE)?.unwrap_or(0.0),
    })
}

fn read_inner_shape(fields: &Fields, name: &str) -> Result<Box<Shape>, RecipeError> {
    let shape = read_shape_at(fields.required(name)?, &fields.path_of(name))?;
    Ok(Box::new(shape))
}

fn read_subtract(fields: &Fields) -> Result<Geometry, RecipeError> {
    fields.allow_only(&["from", "tools"])?;
    Ok(Geometry::Subtract {
        from: read_inner_shape(fields, "from")?,
        tools: read_shapes(fields, "tools", 1)?,
    })
}

fn read_shapes(fields: &Fields, name: &str, minimum: usize) -> Result<Vec<Shape>, RecipeError> {
    let value = fields.required(name)?;
    let Value::Array(items) = value else {
        return Err(fields.error(name, format!("must be a list of shapes, got {value}")));
    };
    if items.len() < minimum {
        let count = items.len();
        return Err(fields.error(
            name,
            format!("must have {minimum} or more shapes, got {count}"),
        ));
    }
    items
        .iter()
        .enumerate()
        .map(|(index, item)| read_shape_at(item, &fields.path_of(&format!("{name}[{index}]"))))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::OPERATIONS;
    use crate::{build_solid, parse_shape};

    #[test]
    fn shows_examples_that_work() {
        for operation in OPERATIONS {
            let shape = parse_shape(operation.example).expect(operation.name);
            build_solid(&shape).expect(operation.name);
        }
    }
}
