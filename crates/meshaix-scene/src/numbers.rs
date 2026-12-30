use serde_json::{Map, Value};

/// Reads an optional list of three numbers that go from `-max` to `max`.
pub fn read_vector(
    fields: &Map<String, Value>,
    name: &str,
    max: f64,
    unit: &str,
) -> Result<Option<[f64; 3]>, String> {
    let Some(value) = fields.get(name) else {
        return Ok(None);
    };
    let Some(items) = value.as_array().filter(|items| items.len() == 3) else {
        return Err(format!("{name}: must be a list of 3 numbers, got {value}"));
    };
    let mut vector = [0.0; 3];
    for (axis, item) in items.iter().enumerate() {
        vector[axis] = read_number(item, -max, max, unit)
            .map_err(|problem| format!("{name}[{axis}]: {problem}"))?;
    }
    Ok(Some(vector))
}

/// Reads a number inside a range.
pub fn read_number(value: &Value, min: f64, max: f64, unit: &str) -> Result<f64, String> {
    value
        .as_f64()
        .filter(|number| (min..=max).contains(number))
        .ok_or_else(|| format!("must be a number from {min} to {max} {unit}, got {value}"))
}
