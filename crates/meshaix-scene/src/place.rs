use meshaix_geometry::Bounds;
use serde_json::{Map, Value};

use crate::alias::FLOOR;

const EXAMPLES: &str = r#"{ "on": "chest" } or { "to": "tabletop", "align": { "x": "min", "z": "before" }, "offset": [0.05, 0, 0] }"#;
const FIELDS: [&str; 4] = ["on", "to", "align", "offset"];
const AXES: [&str; 3] = ["x", "y", "z"];
const MAX_OFFSET: f64 = 10_000.0;
const NANOMETERS: f64 = 1e9;

/// Where a part goes with respect to another one.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub base: Base,
    /// How each axis lines up. An axis without it stays where the recipe puts it.
    pub align: [Option<Align>; 3],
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

impl Place {
    /// Finds the position of a part from the limits of its recipe and the ones of its base.
    pub fn position(&self, part: &Bounds, base: &Bounds) -> [f64; 3] {
        std::array::from_fn(|axis| {
            let (own_min, own_max) = (part.min[axis], part.max[axis]);
            let (min, max) = (base.min[axis], base.max[axis]);
            let aligned = match self.align[axis] {
                None => 0.0,
                Some(Align::Min) => min - own_min,
                Some(Align::Center) => (min + max) / 2.0 - (own_min + own_max) / 2.0,
                Some(Align::Max) => max - own_max,
                Some(Align::Before) => min - own_max,
                Some(Align::After) => max - own_min,
            };
            round_to_nanometers(aligned + self.offset[axis])
        })
    }
}

/// Removes rounding errors such as 0.7000000000000001. Adding zero turns -0 into 0.
fn round_to_nanometers(value: f64) -> f64 {
    (value * NANOMETERS).round() / NANOMETERS + 0.0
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
    let mut align = read_align(fields).map_err(error)?;
    if field == "on" {
        let [x, y, z] = align;
        if z.is_some() {
            return Err(error(
                ".align.z: cannot go with \"on\", which already rests the part on top. \
                 Remove it, or use \"to\""
                    .to_owned(),
            ));
        }
        align = [
            x.or(Some(Align::Center)),
            y.or(Some(Align::Center)),
            Some(Align::After),
        ];
    }
    let offset = read_offset(fields).map_err(error)?;
    let Some(reference) = reference.as_str() else {
        return Err(error(format!(".{field}: must be text, got {reference}")));
    };
    let base = if reference == FLOOR {
        Base::Ground
    } else {
        Base::Part(find_part(reference).map_err(|problem| format!("place.{field}: {problem}"))?)
    };
    Ok(Place {
        base,
        align,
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

fn read_offset(fields: &Map<String, Value>) -> Result<[f64; 3], String> {
    let mut offset = [0.0; 3];
    let Some(value) = fields.get("offset") else {
        return Ok(offset);
    };
    let Some(items) = value.as_array().filter(|items| items.len() == 3) else {
        return Err(format!(".offset: must be a list of 3 numbers, got {value}"));
    };
    for (axis, item) in items.iter().enumerate() {
        offset[axis] = item
            .as_f64()
            .filter(|meters| meters.abs() <= MAX_OFFSET)
            .ok_or_else(|| {
                format!(
                    ".offset[{axis}]: must be a number from -{MAX_OFFSET} to {MAX_OFFSET} m, \
                     got {item}"
                )
            })?;
    }
    Ok(offset)
}
