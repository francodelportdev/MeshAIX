use serde_json::{Map, Value};

/// Reads an optional list of three numbers that go from `-max` to `max`.
pub fn read_vector(
    fields: &Map<String, Value>,
    name: &str,
    max: f64,
    unit: &str,
) -> Result<Option<[f64; 3]>, String> {
    let Some(items) = read_triple(fields, name)? else {
        return Ok(None);
    };
    let mut vector = [0.0; 3];
    for (axis, item) in items.iter().enumerate() {
        vector[axis] = read_axis(item, name, axis, max, unit)?;
    }
    Ok(Some(vector))
}

/// Like `read_vector`, but an axis that is null has no number.
pub fn read_axes(
    fields: &Map<String, Value>,
    name: &str,
    max: f64,
    unit: &str,
) -> Result<Option<[Option<f64>; 3]>, String> {
    let Some(items) = read_triple(fields, name)? else {
        return Ok(None);
    };
    let mut axes = [None; 3];
    for (axis, item) in items.iter().enumerate().filter(|(_, item)| !item.is_null()) {
        axes[axis] = Some(read_axis(item, name, axis, max, unit)?);
    }
    Ok(Some(axes))
}

fn read_triple<'a>(
    fields: &'a Map<String, Value>,
    name: &str,
) -> Result<Option<&'a Vec<Value>>, String> {
    let Some(value) = fields.get(name) else {
        return Ok(None);
    };
    match value.as_array().filter(|items| items.len() == 3) {
        Some(items) => Ok(Some(items)),
        None => Err(format!("{name}: must be a list of 3 numbers, got {value}")),
    }
}

fn read_axis(item: &Value, name: &str, axis: usize, max: f64, unit: &str) -> Result<f64, String> {
    read_number(item, -max, max, unit).map_err(|problem| format!("{name}[{axis}]: {problem}"))
}

/// Reads a number inside a range.
pub fn read_number(value: &Value, min: f64, max: f64, unit: &str) -> Result<f64, String> {
    value
        .as_f64()
        .filter(|number| (min..=max).contains(number))
        .ok_or_else(|| format!("must be a number from {min} to {max} {unit}, got {value}"))
}
