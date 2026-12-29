use std::sync::Arc;

use meshaix_geometry::{
    BuildLimits, Cancellation, Mesh, build_solid_within, read_shape, shaded_mesh,
};
use serde::Serialize;
use serde_json::Value;

use crate::alias::alias_of;
use crate::id::new_id;
use crate::request::{Change, SceneError, Target, parse_request, read_changes};

/// A part of the model.
#[derive(Clone, Debug)]
pub struct Part {
    /// Made by the app, and never changes.
    pub id: String,
    /// The visible name.
    pub name: String,
    /// Made from the name, and unique in the scene.
    pub alias: String,
    /// The shape as it was written.
    pub recipe: Value,
    /// Shared between copies of the scene, because most changes keep most meshes.
    pub mesh: Arc<Mesh>,
}

/// Every part of a model.
#[derive(Clone, Debug, Default)]
pub struct Scene {
    parts: Vec<Part>,
}

/// The parts that a request created or changed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SetPartsResponse {
    pub parts: Vec<PartSummary>,
}

/// How to refer to a part.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PartSummary {
    pub part_id: String,
    pub alias: String,
}

impl Scene {
    /// Lists the parts in the order they were created.
    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    /// Finds a part by its ID or alias.
    pub fn find(&self, reference: &str) -> Option<&Part> {
        self.position(reference)
            .map(|position| &self.parts[position])
    }

    /// Creates or changes the parts of a JSON request, or none of them if one fails.
    pub fn set_parts(&mut self, json: &str) -> Result<SetPartsResponse, SceneError> {
        self.set_parts_unless(json, &Cancellation::default())
    }

    /// Like `set_parts`, but another thread can cancel it.
    pub fn set_parts_unless(
        &mut self,
        json: &str,
        cancellation: &Cancellation,
    ) -> Result<SetPartsResponse, SceneError> {
        let request = parse_request(json)?;
        let changes = read_changes(&request)?;
        let positions = self.resolve(&changes)?;
        let shapes = changes
            .iter()
            .map(|change| {
                read_shape(change.recipe)
                    .map_err(|error| change.error(format!("{}{error}", shape_prefix(&error.path))))
            })
            .collect::<Result<Vec<_>, _>>()?;

        let limits = BuildLimits {
            cancellation: cancellation.clone(),
            ..Default::default()
        };
        let mut parts = self.parts.clone();
        let mut summaries = Vec::with_capacity(changes.len());
        for ((change, position), shape) in changes.iter().zip(positions).zip(&shapes) {
            if cancellation.is_cancelled() {
                return Err(SceneError::cancelled());
            }
            let solid = build_solid_within(shape, &limits)
                .map_err(|error| change.error(format!("{}{error}", shape_prefix(&error.path))))?;
            let mesh = Arc::new(shaded_mesh(&solid));
            let recipe = change.recipe.clone();
            let part = match position {
                Position::Existing(position) => Part {
                    recipe,
                    mesh,
                    ..parts[position].clone()
                },
                Position::New { name, alias } => Part {
                    id: new_id(|id| parts.iter().any(|part| part.id == id))
                        .map_err(|error| change.error(format!("could not make an ID: {error}")))?,
                    name,
                    alias,
                    recipe,
                    mesh,
                },
            };
            summaries.push(PartSummary {
                part_id: part.id.clone(),
                alias: part.alias.clone(),
            });
            match parts.iter_mut().find(|other| other.id == part.id) {
                Some(old) => *old = part,
                None => parts.push(part),
            }
        }
        self.parts = parts;
        Ok(SetPartsResponse { parts: summaries })
    }

    fn position(&self, reference: &str) -> Option<usize> {
        self.parts
            .iter()
            .position(|part| part.id == reference || part.alias == reference)
    }

    /// Finds where each change goes, before spending time on any shape.
    fn resolve(&self, changes: &[Change]) -> Result<Vec<Position>, SceneError> {
        let mut positions: Vec<Position> = Vec::with_capacity(changes.len());
        for change in changes {
            let position = match change.target {
                Target::Existing(reference) => self.resolve_existing(reference),
                Target::New(name) => self.resolve_new(name),
            }
            .map_err(|problem| change.error(problem))?;
            if let Some(first) = positions.iter().position(|other| other.clashes(&position)) {
                return Err(change.error(match &position {
                    Position::Existing(_) => {
                        format!("part_id: parts[{first}] already changes this part. Send it once")
                    }
                    Position::New { alias, .. } => format!(
                        "name: parts[{first}] already uses the alias {alias:?}. Use another name"
                    ),
                }));
            }
            positions.push(position);
        }
        Ok(positions)
    }

    fn resolve_existing(&self, reference: &str) -> Result<Position, String> {
        if let Some(position) = self.position(reference) {
            return Ok(Position::Existing(position));
        }
        if self.parts.is_empty() {
            return Err("part_id: there are no parts yet. Use \"name\" to create one".to_owned());
        }
        let known: Vec<&str> = self.parts.iter().map(|part| part.alias.as_str()).collect();
        Err(format!(
            "part_id: there is no part with this ID or alias. Use one of: {}; \
             or \"name\" to create a part",
            known.join(", ")
        ))
    }

    fn resolve_new(&self, name: &str) -> Result<Position, String> {
        let alias = alias_of(name).map_err(|problem| format!("name: {problem}"))?;
        if let Some(owner) = self.find(&alias) {
            let id = &owner.id;
            return Err(format!(
                "name: the alias {alias:?} is already used by {id}. \
                 Use \"part_id\": {id:?} to change that part, or another name to create one"
            ));
        }
        Ok(Position::New {
            name: name.trim().to_owned(),
            alias,
        })
    }
}

/// Where a change goes in the scene.
enum Position {
    Existing(usize),
    New { name: String, alias: String },
}

impl Position {
    fn clashes(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Existing(first), Self::Existing(second)) => first == second,
            (Self::New { alias: first, .. }, Self::New { alias: second, .. }) => first == second,
            _ => false,
        }
    }
}

/// Completes the path of a problem inside a shape, such as `shape.size[0]`.
fn shape_prefix(path: &str) -> &'static str {
    if path.is_empty() { "shape: " } else { "shape." }
}
