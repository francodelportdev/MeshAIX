use serde::Serialize;
use serde_json::{Map, Value};

use crate::numbers::read_number;

/// What a request can change of a material.
pub const MATERIAL_FIELDS: [&str; 3] = ["color", "metallic", "roughness"];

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
    /// Changes the values of a `material` inside another request.
    pub fn with_nested(&self, value: &Value) -> Result<Self, String> {
        let fields = value.as_object().filter(|fields| !fields.is_empty());
        let fields = fields.ok_or_else(|| {
            format!(
                "material: must be an object such as {}, got {value}",
                r##"{ "color": "#8a5a33", "metallic": 0, "roughness": 0.8 }"##
            )
        })?;
        let mut names = fields.keys();
        if let Some(unknown) = names.find(|name| !MATERIAL_FIELDS.contains(&name.as_str())) {
            let known = MATERIAL_FIELDS.join(", ");
            return Err(format!(
                "material.{unknown}: unknown field, use only: {known}"
            ));
        }
        self.with(fields)
            .map_err(|problem| format!("material.{problem}"))
    }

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
