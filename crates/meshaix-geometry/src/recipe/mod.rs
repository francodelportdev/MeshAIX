mod fields;

use std::error::Error;
use std::fmt;

use serde_json::Value;

use crate::{Geometry, Shape, Transform};
use fields::{Fields, Range};

const LENGTH: Range = Range {
    min: 0.0001,
    max: 10_000.0,
    unit: " m",
};
const COORDINATE: Range = Range {
    min: -10_000.0,
    max: 10_000.0,
    unit: " m",
};
const ANGLE: Range = Range {
    min: -36_000.0,
    max: 36_000.0,
    unit: " degrees",
};
const SCALE: Range = Range {
    min: 0.001,
    max: 1_000.0,
    unit: "",
};

const BOX_EXAMPLE: &str = r#"{ "op": "box", "size": [0.8, 0.5, 0.4] }"#;

/// Why a recipe is not valid, written so an agent can fix it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecipeError {
    /// Where the problem is, such as `size[1]`. Empty for the whole recipe.
    pub path: String,
    pub problem: String,
    pub example: &'static str,
}

impl fmt::Display for RecipeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !self.path.is_empty() {
            write!(f, "{}: ", self.path)?;
        }
        write!(f, "{}. Example: {}", self.problem, self.example)
    }
}

impl Error for RecipeError {}

/// Reads a shape recipe from JSON and checks every value.
pub fn parse_shape(json: &str) -> Result<Shape, RecipeError> {
    let value: Value = serde_json::from_str(json).map_err(|error| RecipeError {
        path: String::new(),
        problem: format!("not valid JSON: {error}"),
        example: BOX_EXAMPLE,
    })?;
    read_shape(&value)
}

fn read_shape(value: &Value) -> Result<Shape, RecipeError> {
    let fields = Fields::new(value, BOX_EXAMPLE)?;
    let geometry = match fields.text("op")? {
        "box" => read_box(&fields)?,
        other => {
            return Err(fields.error("op", format!("unknown operation \"{other}\", use \"box\"")));
        }
    };
    Ok(Shape {
        geometry,
        transform: read_transform(&fields)?,
    })
}

fn read_box(fields: &Fields) -> Result<Geometry, RecipeError> {
    fields.allow_only(&["size"])?;
    Ok(Geometry::Box {
        size: fields.vector("size", LENGTH)?,
    })
}

fn read_transform(fields: &Fields) -> Result<Transform, RecipeError> {
    let default = Transform::default();
    Ok(Transform {
        scale: fields.scale(SCALE)?.unwrap_or(default.scale),
        rotation: fields
            .optional_vector("rotation", ANGLE)?
            .unwrap_or(default.rotation),
        position: fields
            .optional_vector("position", COORDINATE)?
            .unwrap_or(default.position),
    })
}
