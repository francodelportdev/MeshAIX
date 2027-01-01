use crate::{ErrorCode, Part, SceneError};

/// The most parts in a model.
const MAX_PARTS: usize = 2_000;
/// The most triangles in a model, counting every copy.
const MAX_TRIANGLES: usize = 2_000_000;
/// The most text in the recipes of a model, and also in its names. A project file has room for more.
const MAX_TEXT: usize = 12 * 1024 * 1024;
/// How far from the origin a model may reach, in meters. Beyond it, positions lose their precision.
const MAX_DISTANCE: f64 = 1e9;

/// Checks that a model can be calculated, shown and saved.
pub fn check_model(parts: &[Part]) -> Result<(), SceneError> {
    check_count(parts.len())?;
    check_triangles(parts.iter().map(|part| part.solid.triangles.len()).sum())?;
    check_text(parts)?;
    check_distances(parts)
}

/// Checks the number of parts, which is known before building any.
pub fn check_count(parts: usize) -> Result<(), SceneError> {
    if parts > MAX_PARTS {
        return Err(too_large(format!(
            "the model would have {parts} parts, and the limit is {MAX_PARTS}"
        )));
    }
    Ok(())
}

/// Checks the triangles of all the parts together.
pub fn check_triangles(triangles: usize) -> Result<(), SceneError> {
    if triangles > MAX_TRIANGLES {
        return Err(too_large(format!(
            "the model would have {triangles} triangles or more, and the limit is {MAX_TRIANGLES}"
        )));
    }
    Ok(())
}

fn check_text(parts: &[Part]) -> Result<(), SceneError> {
    let originals = parts.iter().filter(|part| part.same_as.is_none());
    let recipes: usize = originals.map(|part| part.recipe.to_string().len()).sum();
    let names: usize = parts
        .iter()
        .map(|part| serde_json::json!([part.name, part.alias]).to_string().len())
        .sum();
    if recipes.max(names) > MAX_TEXT {
        let limit = MAX_TEXT / 1024 / 1024;
        return Err(too_large(format!(
            "the recipes or the names of the model would take more than {limit} MB"
        )));
    }
    Ok(())
}

/// Numbers out of reach would break the view and the checks.
fn check_distances(parts: &[Part]) -> Result<(), SceneError> {
    let is_reachable = |value: f64| value.abs() <= MAX_DISTANCE;
    for part in parts {
        let bounds = part.bounds();
        let numbers = [part.frame.position, bounds.min, bounds.max].concat();
        let scales = [part.frame.scale, part.adjustment.scale];
        if !numbers.into_iter().all(is_reachable)
            || !scales
                .iter()
                .all(|&scale| scale > 0.0 && is_reachable(scale))
            || !part.adjustment.rotation.into_iter().all(is_reachable)
        {
            let problem = "its position, turn or size is too big or too small to calculate with";
            return Err(too_large(format!("{}: {problem}", part.id)));
        }
    }
    Ok(())
}

fn too_large(problem: String) -> SceneError {
    SceneError::of_model(ErrorCode::TooLarge, problem)
}
