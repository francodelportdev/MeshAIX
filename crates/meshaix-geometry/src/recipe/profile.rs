use serde_json::Value;

use super::RecipeError;
use super::fields::{COORDINATE, Fields, LENGTH};
use crate::limits::MAX_POINTS;
use crate::{Contour, ExtrudeProfile};

/// Reads the profile of `extrude`: points, a circle or a rectangle.
pub fn read_extrude_profile(fields: &Fields) -> Result<ExtrudeProfile, RecipeError> {
    let value = fields.required("profile")?;
    if let Some(radius) = only_field(value, "circle") {
        return Ok(ExtrudeProfile::Circle {
            radius: fields.read_number("profile.circle", radius, LENGTH)?,
            segments: fields.segments()?,
        });
    }
    if fields.segments()?.is_some() {
        return Err(fields.error(
            "segments",
            "only works when profile is a circle, such as { \"circle\": 0.2 }".to_owned(),
        ));
    }
    if let Some(size) = only_field(value, "rectangle") {
        return Ok(ExtrudeProfile::Rectangle {
            size: fields.read_vector("profile.rectangle", size, LENGTH)?,
        });
    }
    let Value::Array(items) = value else {
        return Err(fields.error(
            "profile",
            format!(
                "must be a list of points [x, y], {{ \"circle\": radius }} or \
                 {{ \"rectangle\": [width, height] }}, got {value}"
            ),
        ));
    };
    Ok(ExtrudeProfile::Outline(read_contour(fields, items)?))
}

/// Reads the profile of `revolve`: points with the distance to the axis and the height.
pub fn read_revolve_profile(fields: &Fields) -> Result<Contour, RecipeError> {
    let value = fields.required("profile")?;
    let Value::Array(items) = value else {
        return Err(fields.error(
            "profile",
            format!("must be a list of points [distance to the axis, height], got {value}"),
        ));
    };
    let contour = read_contour(fields, items)?;
    for (index, item) in items.iter().enumerate() {
        check_axis_distance(fields, index, &item[0])?;
    }
    Ok(contour)
}

fn only_field<'a>(value: &'a Value, name: &str) -> Option<&'a Value> {
    value.as_object().filter(|map| map.len() == 1)?.get(name)
}

fn read_contour(fields: &Fields, items: &[Value]) -> Result<Contour, RecipeError> {
    let count = items.len();
    if count < 3 {
        return Err(fields.error(
            "profile",
            format!("must have from 3 to {MAX_POINTS} points, got {count}"),
        ));
    }
    if count > MAX_POINTS {
        return Err(fields.error(
            "profile",
            format!(
                "has {count} points, and the limit is {MAX_POINTS}. \
                 Remove points that barely change the outline"
            ),
        ));
    }
    let points = items
        .iter()
        .enumerate()
        .map(|(index, item)| fields.read_vector(&format!("profile[{index}]"), item, COORDINATE))
        .collect::<Result<Vec<_>, _>>()?;
    Contour::new(points).map_err(|error| fields.error("profile", error.to_string()))
}

fn check_axis_distance(fields: &Fields, index: usize, value: &Value) -> Result<(), RecipeError> {
    let is_valid = value
        .as_f64()
        .is_some_and(|distance| distance == 0.0 || distance >= LENGTH.min);
    if is_valid {
        return Ok(());
    }
    Err(fields.error(
        &format!("profile[{index}][0]"),
        format!(
            "the distance to the axis must be 0 or at least {} m, got {value}",
            LENGTH.min
        ),
    ))
}
