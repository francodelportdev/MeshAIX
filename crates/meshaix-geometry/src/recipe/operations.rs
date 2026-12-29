use serde_json::Value;

use super::fields::{Fields, LENGTH, Range};
use super::profile::{read_extrude_profile, read_revolve_profile};
use super::{RecipeError, read_shape};
use crate::round::{auto_segments, flat_radius};
use crate::{Axis, Geometry, Hollow, Opening, Shape};

/// How to read one operation, with a valid example for its errors.
pub struct Operation {
    pub name: &'static str,
    pub example: &'static str,
    pub read: fn(&Fields) -> Result<Geometry, RecipeError>,
}

pub const OPERATIONS: [Operation; 10] = [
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
        example: r#"{ "op": "extrude", "profile": [[0, 0], [0.4, 0], [0, 0.3]], "height": 0.1 }"#,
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
];

const TOP_RADIUS: Range = Range { min: 0.0, ..LENGTH };

fn read_box(fields: &Fields) -> Result<Geometry, RecipeError> {
    fields.allow_only(&["size", "wall", "open"])?;
    let size = fields.vector("size", LENGTH)?;
    let shortest = size.into_iter().fold(f64::INFINITY, f64::min);
    Ok(Geometry::Box {
        size,
        hollow: read_hollow(fields, shortest)?,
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
    let shortest = height.min(2.0 * flat_radius(radius, sides));
    Ok(Geometry::Cylinder {
        radius,
        height,
        axis: fields.axis()?.unwrap_or(Axis::Z),
        segments,
        hollow: read_hollow(fields, shortest)?,
    })
}

fn read_cone(fields: &Fields) -> Result<Geometry, RecipeError> {
    fields.allow_only(&["radius", "height", "top_radius", "axis", "segments"])?;
    Ok(Geometry::Cone {
        radius: fields.number("radius", LENGTH)?,
        top_radius: fields
            .optional_number("top_radius", TOP_RADIUS)?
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
    fields.allow_only(&["profile", "height", "segments"])?;
    Ok(Geometry::Extrude {
        profile: read_extrude_profile(fields)?,
        height: fields.number("height", LENGTH)?,
    })
}

fn read_revolve(fields: &Fields) -> Result<Geometry, RecipeError> {
    fields.allow_only(&["profile", "segments"])?;
    Ok(Geometry::Revolve {
        profile: read_revolve_profile(fields)?,
        segments: fields.segments()?,
    })
}

/// Reads `wall` and `open`, for a shape whose shortest side has the given length.
fn read_hollow(fields: &Fields, shortest: f64) -> Result<Option<Hollow>, RecipeError> {
    let open = fields.opening()?;
    let Some(wall) = fields.optional_number("wall", LENGTH)? else {
        if open.is_some() {
            return Err(fields.error("open", "only works together with wall".to_owned()));
        }
        return Ok(None);
    };
    if shortest - 2.0 * wall < LENGTH.min {
        // Rounded, so the message does not show floating point noise.
        let limit = (shortest / 2.0 * 1e6).round() / 1e6;
        return Err(fields.error(
            "wall",
            format!("must be smaller than {limit} m, half of the shortest side, got {wall}"),
        ));
    }
    Ok(Some(Hollow {
        wall,
        open: open.unwrap_or(Opening::Top),
    }))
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

fn read_subtract(fields: &Fields) -> Result<Geometry, RecipeError> {
    fields.allow_only(&["from", "tools"])?;
    Ok(Geometry::Subtract {
        from: Box::new(read_shape(
            fields.required("from")?,
            &fields.path_of("from"),
        )?),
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
        .map(|(index, item)| read_shape(item, &fields.path_of(&format!("{name}[{index}]"))))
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
