use std::error::Error;
use std::fmt;

use meshaix_geometry::describe_json_error;
use serde_json::{Map, Value};

const EXAMPLE: &str =
    r#"{ "parts": [{ "name": "Chest", "shape": { "op": "box", "size": [0.8, 0.5, 0.4] } }] }"#;
const FIELDS: [&str; 4] = ["part_id", "name", "shape", "place"];

/// Why a list of parts was not applied, written so an agent can fix it.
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
    let change = Change {
        target,
        recipe: fields.get("shape"),
        place: fields.get("place"),
        index,
    };
    if let Some(unknown) = fields.keys().find(|name| !FIELDS.contains(&name.as_str())) {
        let known = FIELDS.join(", ");
        return Err(change.error(format!("{unknown}: unknown field, use only: {known}")));
    }
    match (&change.target, change.recipe, change.place) {
        (Target::New(_), None, _) => {
            Err(change.error(format!("shape: missing field. Example: {EXAMPLE}")))
        }
        (Target::Existing(_), None, None) => {
            Err(change.error("needs \"shape\", \"place\" or both".to_owned()))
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
