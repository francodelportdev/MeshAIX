use meshaix_geometry::Bounds;
use serde_json::{Map, Value};

use crate::alias::{FLOOR, meant_alias};
use crate::numbers::read_vector;
use crate::pose::round_to_nanometers;

const EXAMPLES: &str = r#"{ "on": "foot" } or { "to": "seat", "align": { "x": "min", "z": "before" }, "offset": [0.05, 0, 0] }"#;
const FIELDS: [&str; 4] = ["on", "to", "align", "offset"];
const AXES: [&str; 3] = ["x", "y", "z"];
const MAX_OFFSET: f64 = 10_000.0;

/// Where a part goes with respect to another one.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub base: Base,
    /// How each axis lines up.
    pub align: [Align; 3],
    /// Meters to move after lining up.
    pub offset: [f64; 3],
}

/// What a part is placed against.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Base {
    /// The floor at `z = 0`, which for X and Y is the origin.
    Ground,
    /// The ID of a part, so changing its name does not matter.
    Part(String),
}

/// Which sides of the part and its base touch or match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Min,
    Center,
    Max,
    /// Outside the base, touching its lower side.
    Before,
    /// Outside the base, touching its higher side.
    After,
}

impl Align {
    /// How it is written in a request.
    pub fn name(self) -> &'static str {
        match self {
            Self::Min => "min",
            Self::Center => "center",
            Self::Max => "max",
            Self::Before => "before",
            Self::After => "after",
        }
    }
}

impl Place {
    /// Finds the position of a part from the limits of its recipe and the ones of its base.
    pub fn position(&self, part: &Bounds, base: &Bounds) -> [f64; 3] {
        std::array::from_fn(|axis| {
            let (own_min, own_max) = (part.min[axis], part.max[axis]);
            let (min, max) = (base.min[axis], base.max[axis]);
            let aligned = match self.align[axis] {
                Align::Min => min - own_min,
                Align::Center => (min + max) / 2.0 - (own_min + own_max) / 2.0,
                Align::Max => max - own_max,
                Align::Before => min - own_max,
                Align::After => max - own_min,
            };
            round_to_nanometers(aligned + self.offset[axis])
        })
    }

    /// The point of a part that touches its base, or matches it, in recipe coordinates.
    pub fn contact(&self, part: &Bounds) -> [f64; 3] {
        std::array::from_fn(|axis| match self.align[axis] {
            Align::Min | Align::After => part.min[axis],
            Align::Center => (part.min[axis] + part.max[axis]) / 2.0,
            Align::Max | Align::Before => part.max[axis],
        })
    }
}

/// Reads `place`, using `find_part` to turn an ID or alias into an ID.
pub fn read_place(
    value: &Value,
    find_part: impl Fn(&str) -> Result<String, String>,
) -> Result<Place, String> {
    let error = |problem: String| format!("place{problem}. Example: {EXAMPLES}");
    let Some(fields) = value.as_object() else {
        return Err(error(format!(": must be an object or null, got {value}")));
    };
    if let Some(unknown) = fields.keys().find(|name| !FIELDS.contains(&name.as_str())) {
        let known = FIELDS.join(", ");
        return Err(error(format!(
            ".{unknown}: unknown field, use only: {known}"
        )));
    }
    let (field, reference) = match (fields.get("on"), fields.get("to")) {
        (Some(on), None) => ("on", on),
        (None, Some(to)) => ("to", to),
        (None, None) => return Err(error(": needs \"on\" or \"to\"".to_owned())),
        (Some(_), Some(_)) => {
            return Err(error(
                ": has both \"on\" and \"to\". Use \"on\" to rest on a part, \
                 or \"to\" to line up with it"
                    .to_owned(),
            ));
        }
    };
    let [x, y, mut z] = read_align(fields).map_err(error)?;
    if field == "on" {
        if z.is_some() {
            return Err(error(
                ".align.z: cannot go with \"on\", which already rests the part on top. \
                 Remove it, or use \"to\""
                    .to_owned(),
            ));
        }
        z = Some(Align::After);
    }
    let offset = read_vector(fields, "offset", MAX_OFFSET, "m")
        .map_err(|problem| error(format!(".{problem}")))?
        .unwrap_or_default();
    let Some(reference) = reference.as_str() else {
        return Err(error(format!(".{field}: must be text, got {reference}")));
    };
    let base = if meant_alias(reference).is_some_and(|alias| alias == FLOOR) {
        Base::Ground
    } else {
        Base::Part(find_part(reference).map_err(|problem| format!("place.{field}: {problem}"))?)
    };
    Ok(Place {
        base,
        align: [x, y, z].map(|side| side.unwrap_or(Align::Center)),
        offset,
    })
}

fn read_align(fields: &Map<String, Value>) -> Result<[Option<Align>; 3], String> {
    let mut align = [None; 3];
    let Some(value) = fields.get("align") else {
        return Ok(align);
    };
    let Some(sides) = value.as_object() else {
        return Err(format!(".align: must be an object, got {value}"));
    };
    for (name, side) in sides {
        let Some(axis) = AXES.iter().position(|axis| axis == name) else {
            return Err(format!(".align.{name}: unknown axis, use only: x, y, z"));
        };
        align[axis] = Some(match side.as_str() {
            Some("min") => Align::Min,
            Some("center") => Align::Center,
            Some("max") => Align::Max,
            Some("before") => Align::Before,
            Some("after") => Align::After,
            _ => {
                return Err(format!(
                    ".align.{name}: must be \"min\", \"center\", \"max\", \"before\" or \
                     \"after\", got {side}"
                ));
            }
        });
    }
    Ok(align)
}
