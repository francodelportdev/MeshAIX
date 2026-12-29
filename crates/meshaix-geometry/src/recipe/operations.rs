use super::RecipeError;
use super::fields::{Fields, LENGTH, Range};
use crate::{Axis, Geometry};

/// How to read one operation, with a valid example for its errors.
pub struct Operation {
    pub name: &'static str,
    pub example: &'static str,
    pub read: fn(&Fields) -> Result<Geometry, RecipeError>,
}

pub const OPERATIONS: [Operation; 5] = [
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
];

const TOP_RADIUS: Range = Range { min: 0.0, ..LENGTH };

fn read_box(fields: &Fields) -> Result<Geometry, RecipeError> {
    fields.allow_only(&["size"])?;
    Ok(Geometry::Box {
        size: fields.vector("size", LENGTH)?,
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
    fields.allow_only(&["radius", "height", "axis", "segments"])?;
    Ok(Geometry::Cylinder {
        radius: fields.number("radius", LENGTH)?,
        height: fields.number("height", LENGTH)?,
        axis: fields.axis()?.unwrap_or(Axis::Z),
        segments: fields.segments()?,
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
