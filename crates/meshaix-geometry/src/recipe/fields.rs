use serde_json::{Map, Value};

use super::RecipeError;
use crate::Axis;

const MIN_SEGMENTS: u32 = 3;
const MAX_SEGMENTS: u32 = 128;
const COMMON_FIELDS: [&str; 4] = ["op", "position", "rotation", "scale"];

/// The values a number may take.
#[derive(Clone, Copy)]
pub struct Range {
    pub min: f64,
    pub max: f64,
    pub unit: &'static str,
}

pub const LENGTH: Range = Range {
    min: 0.0001,
    max: 10_000.0,
    unit: " m",
};
pub const COORDINATE: Range = Range {
    min: -10_000.0,
    max: 10_000.0,
    unit: " m",
};
pub const ANGLE: Range = Range {
    min: -36_000.0,
    max: 36_000.0,
    unit: " degrees",
};
pub const SCALE: Range = Range {
    min: 0.001,
    max: 1_000.0,
    unit: "",
};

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

    pub fn number(&self, name: &str, range: Range) -> Result<f64, RecipeError> {
        self.read_number(name, self.required(name)?, range)
    }

    pub fn optional_number(&self, name: &str, range: Range) -> Result<Option<f64>, RecipeError> {
        self.map
            .get(name)
            .map(|value| self.read_number(name, value, range))
            .transpose()
    }

    /// Reads `axis`, the direction a shape is built along.
    pub fn axis(&self) -> Result<Option<Axis>, RecipeError> {
        let Some(value) = self.map.get("axis") else {
            return Ok(None);
        };
        match value.as_str() {
            Some("x") => Ok(Some(Axis::X)),
            Some("y") => Ok(Some(Axis::Y)),
            Some("z") => Ok(Some(Axis::Z)),
            _ => Err(self.error(
                "axis",
                format!("must be \"x\", \"y\" or \"z\", got {value}"),
            )),
        }
    }

    /// Reads `segments`, how many sides a curve has.
    pub fn segments(&self) -> Result<Option<u32>, RecipeError> {
        let Some(value) = self.map.get("segments") else {
            return Ok(None);
        };
        value
            .as_f64()
            .and_then(|number| {
                (MIN_SEGMENTS..=MAX_SEGMENTS).find(|sides| f64::from(*sides) == number)
            })
            .map(Some)
            .ok_or_else(|| {
                self.error(
                    "segments",
                    format!(
                        "must be a whole number from {MIN_SEGMENTS} to {MAX_SEGMENTS}, got {value}"
                    ),
                )
            })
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

    pub fn required(&self, name: &str) -> Result<&'a Value, RecipeError> {
        self.map
            .get(name)
            .ok_or_else(|| self.error(name, "missing field".to_owned()))
    }

    pub fn read_vector<const N: usize>(
        &self,
        name: &str,
        value: &Value,
        range: Range,
    ) -> Result<[f64; N], RecipeError> {
        let Some(items) = value.as_array().filter(|items| items.len() == N) else {
            return Err(self.error(name, format!("must be a list of {N} numbers, got {value}")));
        };
        let mut numbers = [0.0; N];
        for (index, item) in items.iter().enumerate() {
            numbers[index] = self.read_number(&format!("{name}[{index}]"), item, range)?;
        }
        Ok(numbers)
    }

    pub fn read_number(&self, path: &str, value: &Value, range: Range) -> Result<f64, RecipeError> {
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
