use std::error::Error;
use std::fmt;

use meshaix_geometry::describe_json_error;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::numbers::{read_axes, read_number};

const EXAMPLE: &str =
    r#"{ "parts": [{ "name": "Seat", "shape": { "op": "box", "size": [1.4, 0.4, 0.05] } }] }"#;
const COPY_EXAMPLE: &str = r#"{ "name": "Right side", "same_as": "left-side", "mirror": "x", "place": { "on": "ground" } }"#;
const FIELDS: [&str; 7] = [
    "part_id", "name", "shape", "same_as", "mirror", "place", "material",
];

const TRANSFORM_EXAMPLE: &str =
    r#"{ "part_id": "seat", "position": [1, 0, 0], "rotation": [0, 0, 45], "scale": 150 }"#;
const TRANSFORM_FIELDS: [&str; 3] = ["position", "rotation", "scale"];
const MAX_POSITION: f64 = 10_000.0;
const MAX_ROTATION: f64 = 36_000.0;
const MIN_PERCENT: f64 = 1.0;
const MAX_PERCENT: f64 = 10_000.0;

/// Which kind of mistake it was, so the interface can explain it in plain words.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    InvalidRequest,
    InvalidName,
    /// The recipe is wrong, or takes too long to build.
    InvalidShape,
    UnknownPart,
    /// The whole model would pass a limit, and then it could not be saved.
    TooLarge,
    /// A saved model says something that a model cannot have.
    InvalidProject,
    /// Something else was asked before opening another model, and it would be lost.
    ModelChanged,
    /// The agent is changing the model, and nobody else can until it ends.
    AgentWorking,
    Cancelled,
    EngineStopped,
}

/// Why a request was not applied, written so an agent can fix it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneError {
    pub code: ErrorCode,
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
    /// For a problem of the whole model and not of a part.
    pub(crate) fn of_model(code: ErrorCode, problem: String) -> Self {
        Self {
            code,
            part: String::new(),
            problem,
        }
    }

    /// For when the thread that calculates is gone.
    pub fn engine_stopped() -> Self {
        let problem = "the engine stopped. Restart the app".to_owned();
        Self::of_model(ErrorCode::EngineStopped, problem)
    }

    pub(crate) fn agent_working() -> Self {
        let problem = "the agent is working. Wait until it ends, or cancel it".to_owned();
        Self::of_model(ErrorCode::AgentWorking, problem)
    }

    pub(crate) fn cancelled() -> Self {
        Self {
            code: ErrorCode::Cancelled,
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
    /// What is missing in it stays as it was.
    pub material: Option<&'a Value>,
    index: usize,
}

impl Change<'_> {
    pub fn error(&self, problem: String) -> SceneError {
        self.error_with(ErrorCode::InvalidRequest, problem)
    }

    pub fn error_with(&self, code: ErrorCode, problem: String) -> SceneError {
        let (Target::Existing(label) | Target::New(label)) = self.target;
        SceneError {
            code,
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
        code: ErrorCode::InvalidRequest,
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
        material: fields.get("material"),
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
        Target::Existing(_) if !has_form && change.place.is_none() && change.material.is_none() => {
            Err(change.error("needs \"shape\", \"same_as\", \"place\" or \"material\"".to_owned()))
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
        code: ErrorCode::InvalidRequest,
        part: String::new(),
        problem: format!("{problem}. Example: {EXAMPLE}"),
    }
}

/// How to move, turn or scale a part. What is missing stays as it was, also a single axis.
pub struct TransformRequest {
    /// The ID or alias.
    pub part: String,
    /// The final position in the model, in meters.
    pub position: Option<[Option<f64>; 3]>,
    /// The own turn of the part, in degrees.
    pub rotation: Option<[Option<f64>; 3]>,
    /// The own size of the part, in percent.
    pub scale: Option<f64>,
}

/// A request about one part, with its fields still to read.
pub struct PartRequest {
    /// The ID or alias.
    pub part: String,
    pub fields: Map<String, Value>,
    example: &'static str,
}

impl PartRequest {
    pub fn error(&self, code: ErrorCode, problem: &str) -> SceneError {
        SceneError {
            code,
            part: format!("{:?}", self.part),
            problem: format!("{problem}. Example: {}", self.example),
        }
    }

    /// Reads a field that must be there.
    pub fn required<'a, T>(
        &'a self,
        name: &str,
        read: impl Fn(&'a Value) -> Option<T>,
        expected: &str,
    ) -> Result<T, SceneError> {
        let value = self.fields.get(name).ok_or_else(|| {
            self.error(ErrorCode::InvalidRequest, &format!("{name}: missing field"))
        })?;
        read(value).ok_or_else(|| {
            let problem = format!("{name}: must be {expected}, got {value}");
            self.error(ErrorCode::InvalidRequest, &problem)
        })
    }
}

/// Reads a request with `part_id` and maybe the fields in `known`.
pub fn read_part_request(
    json: &str,
    known: &[&str],
    example: &'static str,
) -> Result<PartRequest, SceneError> {
    let error = |problem: String| SceneError {
        code: ErrorCode::InvalidRequest,
        part: String::new(),
        problem: format!("{problem}. Example: {example}"),
    };
    let request: Value =
        serde_json::from_str(json).map_err(|cause| error(describe_json_error(&cause)))?;
    let Value::Object(fields) = request else {
        return Err(error(format!("must be an object, got {request}")));
    };
    let part = read_text(&fields, "part_id")
        .and_then(|part| part.ok_or_else(|| "part_id: missing field".to_owned()))
        .map_err(error)?
        .to_owned();
    let request = PartRequest {
        part,
        fields,
        example,
    };
    let mut names = request.fields.keys();
    if let Some(unknown) = names.find(|name| *name != "part_id" && !known.contains(&&***name)) {
        let known = [&["part_id"], known].concat().join(", ");
        let problem = format!("{unknown}: unknown field, use only: {known}");
        return Err(request.error(ErrorCode::InvalidRequest, &problem));
    }
    Ok(request)
}

/// Reads a request to transform a part.
pub fn read_transform(json: &str) -> Result<TransformRequest, SceneError> {
    let request = read_part_request(json, &TRANSFORM_FIELDS, TRANSFORM_EXAMPLE)?;
    let error = |problem: String| request.error(ErrorCode::InvalidRequest, &problem);
    let fields = &request.fields;
    if fields.len() == 1 {
        return Err(error(
            "needs \"position\", \"rotation\" or \"scale\"".to_owned(),
        ));
    }
    Ok(TransformRequest {
        part: request.part.clone(),
        position: read_axes(fields, "position", MAX_POSITION, "m").map_err(error)?,
        rotation: read_axes(fields, "rotation", MAX_ROTATION, "degrees").map_err(error)?,
        scale: fields
            .get("scale")
            .map(|value| read_number(value, MIN_PERCENT, MAX_PERCENT, "%"))
            .transpose()
            .map_err(|problem| error(format!("scale: {problem}")))?,
    })
}
