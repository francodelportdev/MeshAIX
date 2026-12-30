use serde::Serialize;
use serde_json::{Map, Value};

use crate::numbers::read_number;

/// How the surface of a part looks, without its textures.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Material {
    /// As `#rrggbb`, in lowercase.
    pub color: String,
    /// From 0 to 1.
    pub metallic: f64,
    /// From 0, which shines, to 1.
    pub roughness: f64,
}

impl Default for Material {
    /// Light gray satin.
    fn default() -> Self {
        Self {
            color: "#cccccc".to_owned(),
            metallic: 0.0,
            roughness: 0.5,
        }
    }
}

impl Material {
    /// Changes the values in `fields`. The others stay as they are.
    pub fn with(&self, fields: &Map<String, Value>) -> Result<Self, String> {
        let read_share = |name: &str, current: f64| match fields.get(name) {
            None => Ok(current),
            Some(value) => {
                read_number(value, 0.0, 1.0, "").map_err(|problem| format!("{name}: {problem}"))
            }
        };
        Ok(Self {
            color: match fields.get("color") {
                None => self.color.clone(),
                Some(value) => read_color(value)?,
            },
            metallic: read_share("metallic", self.metallic)?,
            roughness: read_share("roughness", self.roughness)?,
        })
    }
}

fn read_color(value: &Value) -> Result<String, String> {
    value
        .as_str()
        .filter(|color| {
            color.strip_prefix('#').is_some_and(|digits| {
                digits.len() == 6 && digits.chars().all(|digit| digit.is_ascii_hexdigit())
            })
        })
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| format!("color: must be a color such as \"#8a5a33\", got {value}"))
}
