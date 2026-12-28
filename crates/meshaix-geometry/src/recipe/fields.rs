use serde_json::{Map, Value};

use super::RecipeError;

const COMMON_FIELDS: [&str; 4] = ["op", "position", "rotation", "scale"];

/// The values a number may take.
#[derive(Clone, Copy)]
pub struct Range {
    pub min: f64,
    pub max: f64,
    pub unit: &'static str,
}

/// Reads the fields of one shape, reporting where each problem is.
pub struct Fields<'a> {
    map: &'a Map<String, Value>,
    example: &'static str,
}

impl<'a> Fields<'a> {
    pub fn new(value: &'a Value, example: &'static str) -> Result<Self, RecipeError> {
        let Value::Object(map) = value else {
            return Err(RecipeError {
                path: String::new(),
                problem: format!("a shape must be an object, got {value}"),
                example,
            });
        };
        Ok(Self { map, example })
    }

    pub fn error(&self, path: &str, problem: String) -> RecipeError {
        RecipeError {
            path: path.to_owned(),
            problem,
            example: self.example,
        }
    }

    pub fn allow_only(&self, own_fields: &[&str]) -> Result<(), RecipeError> {
        let is_known = |name: &str| own_fields.contains(&name) || COMMON_FIELDS.contains(&name);
        let Some(unknown) = self.map.keys().find(|name| !is_known(name)) else {
            return Ok(());
        };
        let known = [own_fields, &COMMON_FIELDS].concat().join(", ");
        Err(self.error(unknown, format!("unknown field, use only: {known}")))
    }

    pub fn text(&self, name: &str) -> Result<&'a str, RecipeError> {
        let value = self.required(name)?;
        value
            .as_str()
            .ok_or_else(|| self.error(name, format!("must be text, got {value}")))
    }

    pub fn vector(&self, name: &str, range: Range) -> Result<[f64; 3], RecipeError> {
        self.read_vector(name, self.required(name)?, range)
    }

    pub fn optional_vector(
        &self,
        name: &str,
        range: Range,
    ) -> Result<Option<[f64; 3]>, RecipeError> {
        self.map
            .get(name)
            .map(|value| self.read_vector(name, value, range))
            .transpose()
    }

    /// Reads `scale`, which is one number for every axis or one number per axis.
    pub fn scale(&self, range: Range) -> Result<Option<[f64; 3]>, RecipeError> {
        match self.map.get("scale") {
            Some(value) if value.is_number() => {
                Ok(Some([self.read_number("scale", value, range)?; 3]))
            }
            _ => self.optional_vector("scale", range),
        }
    }

    fn required(&self, name: &str) -> Result<&'a Value, RecipeError> {
        self.map
            .get(name)
            .ok_or_else(|| self.error(name, "missing field".to_owned()))
    }

    fn read_vector(
        &self,
        name: &str,
        value: &Value,
        range: Range,
    ) -> Result<[f64; 3], RecipeError> {
        let Some([x, y, z]) = value.as_array().map(Vec::as_slice) else {
            return Err(self.error(name, format!("must be a list of 3 numbers, got {value}")));
        };
        Ok([
            self.read_number(&format!("{name}[0]"), x, range)?,
            self.read_number(&format!("{name}[1]"), y, range)?,
            self.read_number(&format!("{name}[2]"), z, range)?,
        ])
    }

    fn read_number(&self, path: &str, value: &Value, range: Range) -> Result<f64, RecipeError> {
        let Range { min, max, unit } = range;
        value
            .as_f64()
            .filter(|number| (min..=max).contains(number))
            .ok_or_else(|| {
                self.error(
                    path,
                    format!("must be a number from {min} to {max}{unit}, got {value}"),
                )
            })
    }
}
