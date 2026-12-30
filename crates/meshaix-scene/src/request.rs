use std::error::Error;
use std::fmt;

use meshaix_geometry::describe_json_error;
use serde_json::{Map, Value};

use crate::numbers::{read_number, read_vector};

const EXAMPLE: &str =
    r#"{ "parts": [{ "name": "Chest", "shape": { "op": "box", "size": [0.8, 0.5, 0.4] } }] }"#;
const COPY_EXAMPLE: &str =
    r#"{ "name": "Leg 2", "same_as": "leg-1", "mirror": "x", "place": { "on": "ground" } }"#;
const FIELDS: [&str; 6] = ["part_id", "name", "shape", "same_as", "mirror", "place"];

const TRANSFORM_EXAMPLE: &str =
    r#"{ "part_id": "chest", "position": [1, 0, 0], "rotation": [0, 0, 45], "scale": 150 }"#;
const TRANSFORM_FIELDS: [&str; 4] = ["part_id", "position", "rotation", "scale"];
const MAX_POSITION: f64 = 10_000.0;
const MAX_ROTATION: f64 = 36_000.0;
const MIN_PERCENT: f64 = 1.0;
const MAX_PERCENT: f64 = 10_000.0;

/// Why a request was not applied, written so an agent can fix it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneError {
    /// Which part failed, such as `parts[1] "Lid"`. Empty for the whole request.
    pub part: String,
    pub problem: String,
}

impl fmt::Display for SceneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !self.part.is_empty() {
            write!(f, "{}: ", self.part)?;
        }
        write!(f, "{}. Nothing was changed", self.problem)
    }
}

impl Error for SceneError {}

impl SceneError {
    pub(crate) fn cancelled() -> Self {
        Self {
            part: String::new(),
            problem: "the request was cancelled".to_owned(),
        }
    }
}

/// The part that a change is for.
pub enum Target<'a> {
    /// An existing part, by its ID or alias.
    Existing(&'a str),
    /// A new part, by its visible name.
    New(&'a str),
}

/// One item of `parts`, before looking at the scene.
pub struct Change<'a> {
    pub target: Target<'a>,
    pub recipe: Option<&'a Value>,
    /// The ID or alias of the part whose recipe it uses.
    pub same_as: Option<&'a str>,
    pub mirror: Option<&'a Value>,
    /// Null to stop following another part.
    pub place: Option<&'a Value>,
    index: usize,
}

impl Change<'_> {
    pub fn error(&self, problem: String) -> SceneError {
        let (Target::Existing(label) | Target::New(label)) = self.target;
        SceneError {
            part: format!("parts[{}] {label:?}", self.index),
            problem,
        }
    }
}

/// Reads the text of a request.
pub fn parse_request(json: &str) -> Result<Value, SceneError> {
    serde_json::from_str(json).map_err(|error| request_error(&describe_json_error(&error)))
}

/// Reads the changes of a request, without checking the shapes.
pub fn read_changes(request: &Value) -> Result<Vec<Change<'_>>, SceneError> {
    let Some(fields) = request.as_object() else {
        return Err(request_error(
            "the request must be an object with \"parts\"",
        ));
    };
    if let Some(unknown) = fields.keys().find(|name| *name != "parts") {
        return Err(request_error(&format!(
            "{unknown}: unknown field, use only: parts"
        )));
    }
    let items = fields.get("parts").and_then(Value::as_array);
    let Some(items) = items.filter(|items| !items.is_empty()) else {
        return Err(request_error("parts: must be a list with one part or more"));
    };
    items
        .iter()
        .enumerate()
        .map(|(index, item)| read_change(index, item))
        .collect()
}

fn read_change(index: usize, item: &Value) -> Result<Change<'_>, SceneError> {
    let error = |problem: String| SceneError {
        part: format!("parts[{index}]"),
        problem: format!("{problem}. Example: {EXAMPLE}"),
    };
    let Some(fields) = item.as_object() else {
        return Err(error(format!("a part must be an object, got {item}")));
    };
    let target = match (read_text(fields, "part_id"), read_text(fields, "name")) {
        (Err(problem), _) | (_, Err(problem)) => return Err(error(problem)),
        (Ok(Some(reference)), Ok(None)) => Target::Existing(reference),
        (Ok(None), Ok(Some(name))) => Target::New(name),
        (Ok(None), Ok(None)) => {
            return Err(error(
                "needs \"name\" to create a part, or \"part_id\" to change one".to_owned(),
            ));
        }
        (Ok(Some(_)), Ok(Some(_))) => {
            return Err(error(
                "has both \"part_id\" and \"name\". Use \"part_id\" to change a part, \
                 or \"name\" to create one"
                    .to_owned(),
            ));
        }
    };
    let same_as = read_text(fields, "same_as").map_err(error)?;
    let change = Change {
        target,
        recipe: fields.get("shape"),
        same_as,
        mirror: fields.get("mirror"),
        place: fields.get("place"),
        index,
    };
    if let Some(unknown) = fields.keys().find(|name| !FIELDS.contains(&name.as_str())) {
        let known = FIELDS.join(", ");
        return Err(change.error(format!("{unknown}: unknown field, use only: {known}")));
    }
    if change.recipe.is_some() && same_as.is_some() {
        return Err(change.error(format!(
            "has both \"shape\" and \"same_as\". Use \"same_as\" to copy another part, \
             or \"shape\" for its own recipe. Example: {COPY_EXAMPLE}"
        )));
    }
    if change.mirror.is_some() && same_as.is_none() {
        return Err(change.error(format!(
            "mirror: only works together with \"same_as\". Example: {COPY_EXAMPLE}"
        )));
    }
    let has_form = change.recipe.is_some() || same_as.is_some();
    match change.target {
        Target::New(_) if !has_form => Err(change.error(format!(
            "shape: missing field. Example: {EXAMPLE}. \
             To copy another part, use \"same_as\": {COPY_EXAMPLE}"
        ))),
        Target::Existing(_) if !has_form && change.place.is_none() => {
            Err(change.error("needs \"shape\", \"same_as\" or \"place\"".to_owned()))
        }
        _ => Ok(change),
    }
}

fn read_text<'a>(fields: &'a Map<String, Value>, name: &str) -> Result<Option<&'a str>, String> {
    let Some(value) = fields.get(name) else {
        return Ok(None);
    };
    value
        .as_str()
        .map(Some)
        .ok_or_else(|| format!("{name}: must be text, got {value}"))
}

fn request_error(problem: &str) -> SceneError {
    SceneError {
        part: String::new(),
        problem: format!("{problem}. Example: {EXAMPLE}"),
    }
}

/// How to move, turn or scale a part. What is missing stays as it was.
pub struct TransformRequest {
    /// The ID or alias.
    pub part: String,
    /// The final position in the model, in meters.
    pub position: Option<[f64; 3]>,
    /// The own turn of the part, in degrees.
    pub rotation: Option<[f64; 3]>,
    /// The own size of the part, in percent.
    pub scale: Option<f64>,
}

/// Reads a request to transform a part.
pub fn read_transform(json: &str) -> Result<TransformRequest, SceneError> {
    let error = |part: &str, problem: String| SceneError {
        part: part.to_owned(),
        problem: format!("{problem}. Example: {TRANSFORM_EXAMPLE}"),
    };
    let request: Value =
        serde_json::from_str(json).map_err(|cause| error("", describe_json_error(&cause)))?;
    let Some(fields) = request.as_object() else {
        return Err(error("", format!("must be an object, got {request}")));
    };
    let part = read_text(fields, "part_id")
        .and_then(|part| part.ok_or_else(|| "part_id: missing field".to_owned()))
        .map_err(|problem| error("", problem))?;
    let label = format!("{part:?}");
    if let Some(unknown) = fields
        .keys()
        .find(|name| !TRANSFORM_FIELDS.contains(&name.as_str()))
    {
        let known = TRANSFORM_FIELDS.join(", ");
        return Err(error(
            &label,
            format!("{unknown}: unknown field, use only: {known}"),
        ));
    }
    let transform = TransformRequest {
        part: part.to_owned(),
        position: read_vector(fields, "position", MAX_POSITION, "m")
            .map_err(|problem| error(&label, problem))?,
        rotation: read_vector(fields, "rotation", MAX_ROTATION, "degrees")
            .map_err(|problem| error(&label, problem))?,
        scale: fields
            .get("scale")
            .map(|value| read_number(value, MIN_PERCENT, MAX_PERCENT, "%"))
            .transpose()
            .map_err(|problem| error(&label, format!("scale: {problem}")))?,
    };
    if fields.len() == 1 {
        return Err(error(
            &label,
            "needs \"position\", \"rotation\" or \"scale\"".to_owned(),
        ));
    }
    Ok(transform)
}
