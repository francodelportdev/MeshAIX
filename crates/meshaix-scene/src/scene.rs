use std::sync::Arc;

use meshaix_geometry::{
    Bounds, BuildLimits, Cancellation, Mesh, build_solid_within, read_shape, shaded_mesh,
};
use serde::Serialize;
use serde_json::Value;

use crate::alias::alias_of;
use crate::id::new_id;
use crate::layout::{find_circle, place_parts};
use crate::place::{Base, Place, read_place};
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
    /// The limits of the shape before moving it to its position.
    pub recipe_bounds: Bounds,
    /// How it follows another part.
    pub place: Option<Place>,
    /// Where the origin of the recipe is in the model, in meters.
    pub position: [f64; 3],
}

impl Part {
    /// The limits of the part in the model.
    pub fn bounds(&self) -> Bounds {
        let moved = |corner: [f64; 3]| std::array::from_fn(|i| corner[i] + self.position[i]);
        Bounds {
            min: moved(self.recipe_bounds.min),
            max: moved(self.recipe_bounds.max),
        }
    }
}

/// Every part of a model.
#[derive(Clone, Debug, Default)]
pub struct Scene {
    parts: Vec<Part>,
}

/// The parts of a request, and then the ones that moved because they follow them.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SetPartsResponse {
    pub parts: Vec<PartSummary>,
}

/// What changed in a part.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PartSummary {
    pub part_id: String,
    pub alias: String,
    pub position: [f64; 3],
    /// Tells whether the mesh is new. If not, only the position may have changed.
    pub mesh_changed: bool,
}

/// What must be known about a part before building any shape.
#[derive(Clone)]
struct Entry {
    id: String,
    name: String,
    alias: String,
    place: Option<Place>,
}

struct BuiltShape {
    recipe: Value,
    mesh: Arc<Mesh>,
    bounds: Bounds,
}

impl Scene {
    /// Lists the parts in the order they were created.
    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    /// Finds a part by its ID or alias.
    pub fn find(&self, reference: &str) -> Option<&Part> {
        self.parts
            .iter()
            .find(|part| part.id == reference || part.alias == reference)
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
        let mut entries = self.entries();
        let targets = add_targets(&mut entries, &changes)?;
        set_places(&mut entries, &changes, &targets)?;
        let shapes = build_shapes(&changes, cancellation)?;

        let mut parts = self.parts.clone();
        let is_rebuilt: Vec<bool> = shapes.iter().map(Option::is_some).collect();
        for (&target, shape) in targets.iter().zip(shapes) {
            let entry = entries[target].clone();
            apply(&mut parts, target, entry, shape);
        }
        place_parts(&mut parts);

        let sent = targets.iter().copied().zip(is_rebuilt);
        let followers = (0..self.parts.len())
            .filter(|index| !targets.contains(index))
            .filter(|&index| parts[index].position != self.parts[index].position)
            .map(|index| (index, false));
        let summaries = sent
            .chain(followers)
            .map(|(index, mesh_changed)| PartSummary {
                part_id: parts[index].id.clone(),
                alias: parts[index].alias.clone(),
                position: parts[index].position,
                mesh_changed,
            })
            .collect();
        self.parts = parts;
        Ok(SetPartsResponse { parts: summaries })
    }

    /// Deletes a part. The ones placed on it stay where they are, without a base.
    pub fn delete_part(&mut self, reference: &str) -> Result<(), SceneError> {
        let entries = self.entries();
        let index = find_entry(&entries, reference).map_err(|problem| SceneError {
            part: format!("{reference:?}"),
            problem,
        })?;
        let deleted = Base::Part(self.parts.remove(index).id);
        for part in &mut self.parts {
            part.place = part.place.take().filter(|place| place.base != deleted);
        }
        Ok(())
    }

    fn entries(&self) -> Vec<Entry> {
        self.parts
            .iter()
            .map(|part| Entry {
                id: part.id.clone(),
                name: part.name.clone(),
                alias: part.alias.clone(),
                place: part.place.clone(),
            })
            .collect()
    }
}

/// Finds which entry each change is for, adding one for every new part.
fn add_targets(entries: &mut Vec<Entry>, changes: &[Change]) -> Result<Vec<usize>, SceneError> {
    let old_count = entries.len();
    let mut targets = Vec::with_capacity(changes.len());
    for change in changes {
        let target = match change.target {
            Target::Existing(reference) => find_changed(&entries[..old_count], &targets, reference),
            Target::New(name) => new_entry(entries, old_count, &targets, name).map(|entry| {
                entries.push(entry);
                entries.len() - 1
            }),
        };
        targets.push(target.map_err(|problem| change.error(problem))?);
    }
    Ok(targets)
}

fn find_changed(entries: &[Entry], targets: &[usize], reference: &str) -> Result<usize, String> {
    let target = find_entry(entries, reference)
        .map_err(|problem| format!("part_id: {problem}. To create a part, use \"name\" instead"))?;
    if let Some(first) = targets.iter().position(|other| *other == target) {
        return Err(format!(
            "part_id: parts[{first}] already changes this part. Send it once"
        ));
    }
    Ok(target)
}

fn new_entry(
    entries: &[Entry],
    old_count: usize,
    targets: &[usize],
    name: &str,
) -> Result<Entry, String> {
    let alias = alias_of(name).map_err(|problem| format!("name: {problem}"))?;
    if let Some(owner) = entries.iter().position(|entry| entry.alias == alias) {
        if let Some(first) = targets
            .iter()
            .position(|target| *target == owner && owner >= old_count)
        {
            return Err(format!(
                "name: parts[{first}] already uses the alias {alias:?}. Use another name"
            ));
        }
        let id = &entries[owner].id;
        return Err(format!(
            "name: the alias {alias:?} is already used by {id}. \
             Use \"part_id\": {id:?} to change that part, or another name to create one"
        ));
    }
    let id = new_id(|id| entries.iter().any(|entry| entry.id == id))
        .map_err(|error| format!("could not make an ID: {error}"))?;
    Ok(Entry {
        id,
        name: name.trim().to_owned(),
        alias,
        place: None,
    })
}

fn find_entry(entries: &[Entry], reference: &str) -> Result<usize, String> {
    entries
        .iter()
        .position(|entry| entry.id == reference || entry.alias == reference)
        .ok_or_else(|| {
            if entries.is_empty() {
                return "there are no parts yet".to_owned();
            }
            let known: Vec<&str> = entries.iter().map(|entry| entry.alias.as_str()).collect();
            format!(
                "there is no part {reference:?}. The parts are: {}",
                known.join(", ")
            )
        })
}

/// Reads every `place`, which may name parts of the same request in any order.
fn set_places(
    entries: &mut [Entry],
    changes: &[Change],
    targets: &[usize],
) -> Result<(), SceneError> {
    let find_part = |reference: &str| {
        find_entry(entries, reference)
            .map(|index| entries[index].id.clone())
            .map_err(|problem| format!("{problem}. For the floor, use \"ground\""))
    };
    let mut new_places = Vec::new();
    for (change, &target) in changes.iter().zip(targets) {
        let place = match change.place {
            None => continue,
            Some(Value::Null) => None,
            Some(value) => {
                Some(read_place(value, find_part).map_err(|problem| change.error(problem))?)
            }
        };
        new_places.push((target, place));
    }
    for (target, place) in new_places {
        entries[target].place = place;
    }
    reject_circles(entries, changes, targets)
}

fn reject_circles(
    entries: &[Entry],
    changes: &[Change],
    targets: &[usize],
) -> Result<(), SceneError> {
    let ids: Vec<&str> = entries.iter().map(|entry| entry.id.as_str()).collect();
    let places: Vec<Option<&Place>> = entries.iter().map(|entry| entry.place.as_ref()).collect();
    let Some(circle) = find_circle(&ids, &places, targets) else {
        return Ok(());
    };
    let first = targets.iter().position(|target| *target == circle[0]);
    let names: Vec<&str> = circle
        .iter()
        .map(|&index| entries[index].alias.as_str())
        .collect();
    let problem = format!(
        "place: the parts follow each other in a circle: {}. \
         Place one of them on \"ground\" or on a part outside the circle",
        names.join(" -> ")
    );
    Err(changes[first.unwrap_or(0)].error(problem))
}

/// Checks every recipe first, because building is much slower.
fn build_shapes(
    changes: &[Change],
    cancellation: &Cancellation,
) -> Result<Vec<Option<BuiltShape>>, SceneError> {
    let shapes = changes
        .iter()
        .map(|change| {
            let Some(recipe) = change.recipe else {
                return Ok(None);
            };
            read_shape(recipe)
                .map(|shape| Some((recipe, shape)))
                .map_err(|error| change.error(format!("{}{error}", shape_prefix(&error.path))))
        })
        .collect::<Result<Vec<_>, _>>()?;

    let limits = BuildLimits {
        cancellation: cancellation.clone(),
        ..Default::default()
    };
    changes
        .iter()
        .zip(shapes)
        .map(|(change, shape)| {
            let Some((recipe, shape)) = shape else {
                return Ok(None);
            };
            if cancellation.is_cancelled() {
                return Err(SceneError::cancelled());
            }
            let solid = build_solid_within(&shape, &limits)
                .map_err(|error| change.error(format!("{}{error}", shape_prefix(&error.path))))?;
            Ok(Some(BuiltShape {
                recipe: recipe.clone(),
                mesh: Arc::new(shaded_mesh(&solid)),
                bounds: solid.bounds(),
            }))
        })
        .collect()
}

/// Updates a part, or adds it at the end. A new part always has a shape.
fn apply(parts: &mut Vec<Part>, target: usize, entry: Entry, shape: Option<BuiltShape>) {
    if let Some(part) = parts.get_mut(target) {
        part.place = entry.place;
        if let Some(shape) = shape {
            part.recipe = shape.recipe;
            part.mesh = shape.mesh;
            part.recipe_bounds = shape.bounds;
        }
    } else if let Some(shape) = shape {
        parts.push(Part {
            id: entry.id,
            name: entry.name,
            alias: entry.alias,
            recipe: shape.recipe,
            mesh: shape.mesh,
            recipe_bounds: shape.bounds,
            place: entry.place,
            position: [0.0; 3],
        });
    }
}

/// Completes the path of a problem inside a shape, such as `shape.size[0]`.
fn shape_prefix(path: &str) -> &'static str {
    if path.is_empty() { "shape: " } else { "shape." }
}
