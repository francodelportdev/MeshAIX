use std::sync::{Arc, OnceLock};

use meshaix_geometry::{
    Bounds, BuildLimits, Cancellation, Mesh, Solid, SurfaceTree, build_solid_within, read_shape,
    shaded_mesh,
};
use serde::Serialize;
use serde_json::Value;

use crate::alias::alias_of;
use crate::checks::{Warning, check_parts, join_bounds, limit_warnings};
use crate::id::new_id;
use crate::layout::{find_circle, place_parts, sort_bases_first};
use crate::place::{Base, Place, read_place};
use crate::pose::{Frame, Point, Pose, round_to_nanometers, subtract};
use crate::request::{Change, SceneError, Target, parse_request, read_changes, read_transform};
use crate::transform::{keep_look, rescale_from_full_size, transform};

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
    /// The exact shape, in recipe coordinates.
    pub solid: Arc<Solid>,
    /// The limits of the shape in recipe coordinates.
    pub recipe_bounds: Bounds,
    /// How it follows another part.
    pub place: Option<Place>,
    /// What was changed by hand. A new recipe keeps it.
    pub adjustment: Adjustment,
    /// Where the part ends up in the model. Calculated from the rest.
    pub frame: Frame,
    /// Kept until the part moves or changes its shape, because it is slow to build.
    surface: Arc<OnceLock<SurfaceTree>>,
}

/// How a part was moved, turned and scaled apart from its recipe and its place.
#[derive(Clone, Debug, PartialEq)]
pub struct Adjustment {
    /// Meters, in the recipe coordinates of its base.
    pub shift: Point,
    /// Degrees around each axis, without the turn of its base.
    pub rotation: Point,
    /// 1 is the size of the recipe, without the scale of its base.
    pub scale: f64,
}

impl Default for Adjustment {
    fn default() -> Self {
        Self {
            shift: [0.0; 3],
            rotation: [0.0; 3],
            scale: 1.0,
        }
    }
}

impl Part {
    /// The limits of the part in the model.
    pub fn bounds(&self) -> Bounds {
        Bounds::around(self.model_points())
    }

    /// The corners of the shape in the model.
    pub fn model_points(&self) -> impl Iterator<Item = Point> {
        self.solid
            .positions
            .iter()
            .map(|point| self.frame.apply(*point))
    }

    /// The surface of the part in the model, to measure distances.
    pub(crate) fn surface(&self) -> &SurfaceTree {
        self.surface
            .get_or_init(|| SurfaceTree::new(&self.solid, |point| self.frame.apply(point)))
    }

    /// Stops following the base, without moving.
    fn detach(&mut self) {
        let (rotation, scale) = Frame::model().compensate(&self.frame);
        self.place = None;
        self.adjustment = Adjustment {
            shift: self.frame.position,
            rotation,
            scale,
        };
    }
}

/// Every part of a model.
#[derive(Clone, Debug, Default)]
pub struct Scene {
    parts: Vec<Part>,
}

/// The parts of a request, and then the ones that moved because they follow them.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ChangedParts {
    pub parts: Vec<PartSummary>,
    /// The size of the whole model.
    pub model: Extent,
    /// Possible mistakes in the whole model, up to 10. The parts that changed go first.
    pub warnings: Vec<Warning>,
    /// How many more warnings there are.
    pub warnings_left_out: usize,
}

/// How much space something takes in the model, in meters.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Extent {
    pub size: Point,
    pub bounds: Limits,
}

/// The lowest and the highest value on every axis.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Limits {
    pub min: Point,
    pub max: Point,
}

impl From<Bounds> for Extent {
    fn from(Bounds { min, max }: Bounds) -> Self {
        let [min, max] = [min, max].map(|point| point.map(round_to_nanometers));
        Self {
            size: subtract(max, min).map(round_to_nanometers),
            bounds: Limits { min, max },
        }
    }
}

/// What changed in a part.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PartSummary {
    pub part_id: String,
    pub alias: String,
    #[serde(flatten)]
    pub extent: Extent,
    pub pose: Pose,
    /// Tells whether the mesh is new. If not, only the pose may have changed.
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
    solid: Arc<Solid>,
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
    pub fn set_parts(&mut self, json: &str) -> Result<ChangedParts, SceneError> {
        self.set_parts_unless(json, &Cancellation::default())
    }

    /// Like `set_parts`, but another thread can cancel it.
    pub fn set_parts_unless(
        &mut self,
        json: &str,
        cancellation: &Cancellation,
    ) -> Result<ChangedParts, SceneError> {
        let request = parse_request(json)?;
        let changes = read_changes(&request)?;
        let mut entries = self.entries();
        let targets = add_targets(&mut entries, &changes)?;
        set_places(&mut entries, &changes, &targets)?;
        let shapes = build_shapes(&changes, cancellation)?;

        let mut parts = self.parts.clone();
        let is_rebuilt: Vec<bool> = shapes.iter().map(Option::is_some).collect();
        let mut newly_placed = Vec::new();
        for (&target, shape) in targets.iter().zip(shapes) {
            let entry = entries[target].clone();
            if apply(&mut parts, target, entry, shape) {
                newly_placed.push(target);
            }
        }
        place_parts(&mut parts);
        // A part takes its turn and size from its base, so bases must be ready before.
        sort_bases_first(&parts, &mut newly_placed);
        for index in newly_placed {
            let old = &self.parts[index];
            if base_of(&parts[index]) != base_of(old) {
                keep_look(&mut parts, index, &old.frame);
            }
            rescale_from_full_size(&mut parts, index);
        }

        let sent: Vec<(usize, bool)> = targets.into_iter().zip(is_rebuilt).collect();
        self.replace_parts(parts, &sent, cancellation)
    }

    /// Moves, turns or scales a part from a JSON request. The ones that follow it go with it.
    pub fn transform_part(&mut self, json: &str) -> Result<ChangedParts, SceneError> {
        self.transform_part_unless(json, &Cancellation::default())
    }

    /// Like `transform_part`, but another thread can cancel it.
    pub fn transform_part_unless(
        &mut self,
        json: &str,
        cancellation: &Cancellation,
    ) -> Result<ChangedParts, SceneError> {
        let request = read_transform(json)?;
        let index = self.find_index(&request.part)?;
        let mut parts = self.parts.clone();
        transform(&mut parts, index, &request);
        self.replace_parts(parts, &[(index, false)], cancellation)
    }

    /// Changes the list of parts, and reports the ones sent and the ones that moved.
    fn replace_parts(
        &mut self,
        mut parts: Vec<Part>,
        sent: &[(usize, bool)],
        cancellation: &Cancellation,
    ) -> Result<ChangedParts, SceneError> {
        for (part, old) in parts.iter_mut().zip(&self.parts) {
            if part.frame != old.frame || !Arc::ptr_eq(&part.solid, &old.solid) {
                part.surface = Arc::default();
            }
        }
        let warnings = check_parts(&parts, cancellation);
        if cancellation.is_cancelled() {
            return Err(SceneError::cancelled());
        }
        let bounds: Vec<Bounds> = parts.iter().map(Part::bounds).collect();
        let followers = (0..self.parts.len())
            .filter(|index| !sent.iter().any(|(other, _)| other == index))
            .filter(|&index| parts[index].frame.pose() != self.parts[index].frame.pose())
            .map(|index| (index, false));
        let summaries: Vec<PartSummary> = sent
            .iter()
            .copied()
            .chain(followers)
            .map(|(index, mesh_changed)| PartSummary {
                part_id: parts[index].id.clone(),
                alias: parts[index].alias.clone(),
                extent: bounds[index].into(),
                pose: parts[index].frame.pose(),
                mesh_changed,
            })
            .collect();
        let ids: Vec<&str> = summaries.iter().map(|part| &*part.part_id).collect();
        let (requested, moved) = ids.split_at(sent.len());
        let (warnings, warnings_left_out) = limit_warnings(warnings, [requested, moved]);
        self.parts = parts;
        Ok(ChangedParts {
            parts: summaries,
            model: join_bounds(&bounds).into(),
            warnings,
            warnings_left_out,
        })
    }

    /// Deletes a part. The ones placed on it stay where they are, without a base.
    pub fn delete_part(&mut self, reference: &str) -> Result<(), SceneError> {
        let index = self.find_index(reference)?;
        let deleted = Base::Part(self.parts.remove(index).id);
        for part in &mut self.parts {
            if part
                .place
                .as_ref()
                .is_some_and(|place| place.base == deleted)
            {
                part.detach();
            }
        }
        Ok(())
    }

    fn find_index(&self, reference: &str) -> Result<usize, SceneError> {
        find_entry(&self.entries(), reference).map_err(|problem| SceneError {
            part: format!("{reference:?}"),
            problem,
        })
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
                solid: Arc::new(solid),
            }))
        })
        .collect()
}

/// The part it follows. The ground does not turn or scale, so it counts as none.
fn base_of(part: &Part) -> Option<&str> {
    match &part.place.as_ref()?.base {
        Base::Ground => None,
        Base::Part(id) => Some(id),
    }
}

/// Updates a part, or adds it at the end. A new part always has a shape.
///
/// Tells whether an existing part has a new place.
fn apply(parts: &mut Vec<Part>, target: usize, entry: Entry, shape: Option<BuiltShape>) -> bool {
    let Some(part) = parts.get_mut(target) else {
        parts.extend(shape.map(|shape| Part {
            id: entry.id,
            name: entry.name,
            alias: entry.alias,
            recipe: shape.recipe,
            mesh: shape.mesh,
            solid: shape.solid,
            recipe_bounds: shape.bounds,
            place: entry.place,
            adjustment: Adjustment::default(),
            frame: Frame::model(),
            surface: Arc::default(),
        }));
        return false;
    };
    if let Some(shape) = shape {
        part.recipe = shape.recipe;
        part.mesh = shape.mesh;
        part.solid = shape.solid;
        part.recipe_bounds = shape.bounds;
    }
    if part.place == entry.place {
        return false;
    }
    if entry.place.is_none() {
        part.detach();
        return false;
    }
    part.place = entry.place;
    // The new place must not depend on where the part was.
    part.adjustment.shift = [0.0; 3];
    true
}

/// Completes the path of a problem inside a shape, such as `shape.size[0]`.
fn shape_prefix(path: &str) -> &'static str {
    if path.is_empty() { "shape: " } else { "shape." }
}
