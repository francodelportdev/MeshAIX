mod fields;
mod operations;
mod profile;

use std::error::Error;
use std::fmt;

use serde_json::Value;

use crate::limits::MAX_LEVELS;
use crate::{Shape, Transform};
use fields::{ANGLE, COORDINATE, Fields, SCALE};
use operations::OPERATIONS;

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
        problem: describe_json_error(&error),
        example: OPERATIONS[0].example,
    })?;
    read_shape(&value)
}

/// Reads a shape recipe that is already JSON data and checks every value.
pub fn read_shape(value: &Value) -> Result<Shape, RecipeError> {
    read_shape_at(value, "")
}

/// Explains why a text is not valid JSON.
pub fn describe_json_error(error: &serde_json::Error) -> String {
    // The parser stops very deep recipes on its own, before their levels can be counted.
    if error.to_string().starts_with("recursion limit exceeded") {
        return format!(
            "the part has more than 60 levels of shapes inside shapes, and the limit is \
             {MAX_LEVELS}. Put the shapes in one union or subtract instead of nesting them"
        );
    }
    format!("not valid JSON: {error}")
}

/// Reads a shape found at `path`, which is empty for the whole recipe.
fn read_shape_at(value: &Value, path: &str) -> Result<Shape, RecipeError> {
    let fields = Fields::new(value, path, OPERATIONS[0].example)?;
    let name = fields.text("op")?;
    let Some(operation) = OPERATIONS.iter().find(|operation| operation.name == name) else {
        let known = OPERATIONS.map(|operation| operation.name).join(", ");
        return Err(fields.error(
            "op",
            format!("unknown operation \"{name}\", use one of: {known}"),
        ));
    };
    let fields = Fields::new(value, path, operation.example)?;
    Ok(Shape {
        geometry: (operation.read)(&fields)?,
        transform: read_transform(&fields)?,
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
