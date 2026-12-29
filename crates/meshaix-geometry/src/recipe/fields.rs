use serde_json::{Map, Value};

use super::RecipeError;
use crate::build::field_path;
use crate::{Axis, Opening};

const MIN_SEGMENTS: u32 = 3;
const MAX_SEGMENTS: u32 = 128;
const MIN_COUNT: u32 = 2;
const MAX_COUNT: u32 = 256;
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
    path: &'a str,
    example: &'static str,
}

impl<'a> Fields<'a> {
    pub fn new(
        value: &'a Value,
        path: &'a str,
        example: &'static str,
    ) -> Result<Self, RecipeError> {
        let Value::Object(map) = value else {
            return Err(RecipeError {
                path: path.to_owned(),
                problem: format!("a shape must be an object, got {value}"),
                example,
            });
        };
        Ok(Self { map, path, example })
    }

    /// Where a field is in the whole recipe, such as `tools[0].size`.
    pub fn path_of(&self, field: &str) -> String {
        field_path(self.path, field)
    }

    pub fn error(&self, field: &str, problem: String) -> RecipeError {
        RecipeError {
            path: self.path_of(field),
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

    /// Reads `open`, the ends of a hollow shape without a wall.
    pub fn opening(&self) -> Result<Option<Opening>, RecipeError> {
        let Some(value) = self.map.get("open") else {
            return Ok(None);
        };
        match value.as_str() {
            Some("top") => Ok(Some(Opening::Top)),
            Some("bottom") => Ok(Some(Opening::Bottom)),
            Some("both") => Ok(Some(Opening::Both)),
            Some("none") => Ok(Some(Opening::None)),
            _ => Err(self.error(
                "open",
                format!("must be \"top\", \"bottom\", \"both\" or \"none\", got {value}"),
            )),
        }
    }

    /// Reads `segments`, how many sides a curve has.
    pub fn segments(&self) -> Result<Option<u32>, RecipeError> {
        self.map
            .get("segments")
            .map(|value| self.read_whole_number("segments", value, MIN_SEGMENTS, MAX_SEGMENTS))
            .transpose()
    }

    /// Reads `count`, how many copies there are with the original.
    pub fn count(&self) -> Result<u32, RecipeError> {
        self.read_whole_number("count", self.required("count")?, MIN_COUNT, MAX_COUNT)
    }

    fn read_whole_number(
        &self,
        name: &str,
        value: &Value,
        min: u32,
        max: u32,
    ) -> Result<u32, RecipeError> {
        value
            .as_f64()
            .and_then(|number| (min..=max).find(|whole| f64::from(*whole) == number))
            .ok_or_else(|| {
                self.error(
                    name,
                    format!("must be a whole number from {min} to {max}, got {value}"),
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
