use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use meshaix_geometry::{
    Bounds, BuildLimits, Cancellation, Mesh, Solid, SurfaceTree, build_solid_within, read_shape,
};
use serde::Serialize;
use serde_json::Value;

use crate::alias::{alias_of, meant_alias};
use crate::checks::{Warning, check_parts, join_bounds, limit_warnings};
use crate::form::{CopyOf, Form, Mirror};
use crate::id::new_id;
use crate::layout::{Groups, find_bases, find_circle, place_parts};
use crate::limits::{check_count, check_model, check_triangles};
use crate::material::Material;
use crate::names::{PartNames, translate_names};
use crate::place::{Base, Place, read_place};
use crate::pose::{Frame, Point, Pose, round_to_nanometers, subtract};
use crate::request::{
    Change, ErrorCode, SceneError, Target, parse_request, read_changes, read_transform,
};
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
    /// The shape as it was written. A copy has the recipe of its original.
    pub recipe: Arc<Value>,
    /// The part this one copies, if any.
    pub same_as: Option<CopyOf>,
    /// How the recipe is reflected, with everything its originals add.
    pub mirror: Mirror,
    /// Tells meshes apart. Copies share it.
    pub mesh_id: u64,
    /// The mesh of the recipe, without `mirror`. Shared by the copies of a part.
    pub mesh: Arc<Mesh>,
    /// The exact shape with `mirror`, in recipe coordinates.
    pub solid: Arc<Solid>,
    /// The limits of the shape in recipe coordinates.
    pub recipe_bounds: Bounds,
    /// How it follows another part.
    pub place: Option<Place>,
    /// What was changed by hand. A new recipe keeps it.
    pub adjustment: Adjustment,
    /// Its own, also in a copy.
    pub material: Material,
    pub is_visible: bool,
    /// Where the part ends up in the model. Calculated from the rest.
    pub frame: Frame,
    /// Kept until the part moves or changes its shape, because it is slow to build.
    pub(crate) surface: Arc<OnceLock<SurfaceTree>>,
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

impl Adjustment {
    /// Tells whether they look the same. Writing the number on screen again leaves a tiny difference.
    fn is_like(&self, other: &Self) -> bool {
        let rounded = |adjustment: &Self| {
            (
                adjustment.shift.map(round_to_nanometers),
                adjustment.rotation.map(round_to_nanometers),
                round_to_nanometers(adjustment.scale),
            )
        };
        rounded(self) == rounded(other)
    }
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

    /// Tells whether nothing that the user or the agent can change is different.
    fn is_like(&self, other: &Self) -> bool {
        self.id == other.id
            && self.name == other.name
            && self.alias == other.alias
            && self.recipe == other.recipe
            && self.same_as == other.same_as
            && self.mirror == other.mirror
            && self.place == other.place
            && self.material == other.material
            && self.is_visible == other.is_visible
            && self.adjustment.is_like(&other.adjustment)
    }

    /// Tells whether the warnings about the part may be different.
    fn needs_check(&self, old: &Self) -> bool {
        self.id != old.id
            || self.alias != old.alias
            || self.place != old.place
            || self.has_moved(old)
    }

    fn has_moved(&self, old: &Self) -> bool {
        self.frame != old.frame || !Arc::ptr_eq(&self.solid, &old.solid)
    }

    /// Tells whether the viewer has to change something.
    fn looks_different(&self, old: &Self) -> bool {
        self.name != old.name
            || self.alias != old.alias
            || self.material != old.material
            || self.is_visible != old.is_visible
            || self.mirror != old.mirror
            || self.mesh_id != old.mesh_id
            || self.frame.pose() != old.frame.pose()
            || base_of(self) != base_of(old)
            || !self.adjustment.is_like(&old.adjustment)
    }

    fn form(&self) -> Form {
        Form {
            recipe: self.recipe.clone(),
            mirror: self.mirror,
            mesh_id: self.mesh_id,
            mesh: self.mesh.clone(),
            solid: self.solid.clone(),
            bounds: self.recipe_bounds,
        }
    }

    fn set_form(&mut self, form: Form) {
        self.recipe = form.recipe;
        self.mirror = form.mirror;
        self.mesh_id = form.mesh_id;
        self.mesh = form.mesh;
        self.solid = form.solid;
        self.recipe_bounds = form.bounds;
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
    pub(crate) parts: Vec<Part>,
    /// Every warning about the parts, kept because looking for them is slow.
    pub(crate) warnings: Vec<Warning>,
}

/// The parts of a request, and then the ones that moved because they follow them.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ChangedParts {
    pub parts: Vec<PartSummary>,
    /// The IDs of all the parts in the model. The ones that are not here were deleted.
    pub order: Vec<String>,
    /// Parts that follow one that changed its size and kept their own, so they may not fit.
    pub followers: Vec<Follower>,
    /// The size of the whole model.
    pub model: Extent,
    /// Possible mistakes in the whole model, up to 10. The parts that changed go first.
    pub warnings: Vec<Warning>,
    /// How many more warnings there are.
    pub warnings_left_out: usize,
}

/// A part to review because the one it follows has another size.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Follower {
    pub part_id: String,
    pub alias: String,
    /// The alias of the part it is placed on.
    pub follows: String,
    /// Meters in the model.
    pub size: Point,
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
    pub name: String,
    pub alias: String,
    #[serde(flatten)]
    pub extent: Extent,
    pub pose: Pose,
    /// Degrees around each axis, without the turn of its base.
    pub own_rotation: Point,
    /// 1 is the size of the recipe, without the scale of its base.
    pub own_scale: f64,
    /// The ID of the part it is placed on, if any.
    pub follows: Option<String>,
    /// Tells whether it was moved, turned or scaled by hand, so it can be reset.
    pub is_adjusted: bool,
    pub material: Material,
    #[serde(rename = "visible")]
    pub is_visible: bool,
    /// The axes along which the mesh must be reflected.
    pub mirror: Mirror,
    /// Which mesh it has. Copies share it, so it can be asked for only once.
    pub mesh_id: u64,
    /// Tells whether the part has another mesh than before.
    pub mesh_changed: bool,
}

/// Where a part would be after a change that was not applied.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PartPose {
    pub part_id: String,
    pub pose: Pose,
}

/// What must be known about a part before building any shape.
#[derive(Clone)]
struct Entry {
    id: String,
    name: String,
    alias: String,
    same_as: Option<CopyOf>,
    place: Option<Place>,
    material: Material,
}

/// The names of the parts that are different between two models.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct PartChanges {
    /// Also the new ones.
    pub changed: Vec<String>,
    pub deleted: Vec<String>,
}

impl PartChanges {
    /// Tells whether both models have the same.
    pub fn is_empty(&self) -> bool {
        self.changed.is_empty() && self.deleted.is_empty()
    }
}

impl Scene {
    /// Lists the parts in the order they were created.
    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    /// Lists every possible mistake in the model.
    pub fn warnings(&self) -> &[Warning] {
        &self.warnings
    }

    /// Finds a part by its ID or alias.
    pub fn find(&self, reference: &str) -> Option<&Part> {
        let keys = self.parts.iter().map(|part| (&*part.id, &*part.alias));
        find_reference(keys, reference).map(|index| &self.parts[index])
    }

    /// Finds the mesh of the parts with a `mesh_id`, unless they all changed to another one.
    pub fn find_mesh(&self, mesh_id: u64) -> Option<&Mesh> {
        let part = self.parts.iter().find(|part| part.mesh_id == mesh_id)?;
        Some(&part.mesh)
    }

    /// Creates or changes the parts of a JSON request, or none of them if one fails.
    pub fn set_parts(&mut self, json: &str) -> Result<ChangedParts, SceneError> {
        self.set_parts_unless(json, &Cancellation::default())
    }

    /// Like `set_parts`, but another thread can cancel it.
    pub(crate) fn set_parts_unless(
        &mut self,
        json: &str,
        cancellation: &Cancellation,
    ) -> Result<ChangedParts, SceneError> {
        self.apply_changes(&parse_request(json)?, cancellation)
    }

    /// Creates the parts of a request with their names in another language.
    pub(crate) fn set_translated_parts(
        &mut self,
        json: &str,
        names: &PartNames,
        cancellation: &Cancellation,
    ) -> Result<ChangedParts, SceneError> {
        let mut request = parse_request(json)?;
        translate_names(&mut request, names);
        self.apply_changes(&request, cancellation)
    }

    fn apply_changes(
        &mut self,
        request: &Value,
        cancellation: &Cancellation,
    ) -> Result<ChangedParts, SceneError> {
        let changes = read_changes(request)?;
        let mut entries = self.entries();
        let targets = add_targets(&mut entries, &changes)?;
        check_count(entries.len())?;
        set_places(&mut entries, &changes, &targets)?;
        set_originals(&mut entries, &changes, &targets)?;
        set_materials(&mut entries, &changes, &targets)?;
        let mut forms = vec![None; entries.len()];
        for (&target, form) in
            targets
                .iter()
                .zip(self.build_forms(&changes, &targets, cancellation)?)
        {
            forms[target] = form.map(|form| self.keep_mirror(target, form));
        }
        self.copy_forms(&entries, &mut forms)?;

        let mut parts = self.parts.clone();
        let mut newly_placed = Vec::new();
        for (index, (entry, form)) in entries.into_iter().zip(forms).enumerate() {
            if apply(&mut parts, index, entry, form) {
                newly_placed.push(index);
            }
        }
        let groups = Groups::of(&parts);
        place_parts(&mut parts, &groups);
        // A part takes its turn and size from its base, so bases must be ready before.
        groups.sort_bases_first(&mut newly_placed);
        for index in newly_placed {
            if cancellation.is_cancelled() {
                return Err(SceneError::cancelled());
            }
            let old = &self.parts[index];
            if base_of(&parts[index]) != base_of(old) {
                keep_look(&mut parts, &groups, index, &old.frame);
            }
            rescale_from_full_size(&mut parts, &groups, index);
        }

        let followers = self.find_followers(&parts, &groups, &targets);
        self.replace_parts(parts, &targets, followers, cancellation)
    }

    /// Checks every recipe first, because building is much slower.
    fn build_forms(
        &self,
        changes: &[Change],
        targets: &[usize],
        cancellation: &Cancellation,
    ) -> Result<Vec<Option<Form>>, SceneError> {
        let shapes = changes
            .iter()
            .zip(targets)
            .map(|(change, &target)| {
                let Some(recipe) = change
                    .recipe
                    .filter(|recipe| !self.has_recipe(target, recipe))
                else {
                    return Ok(None);
                };
                read_shape(recipe)
                    .map(|shape| Some((recipe, shape)))
                    .map_err(|error| {
                        change.error_with(
                            ErrorCode::InvalidShape,
                            format!("{}{error}", shape_prefix(&error.path)),
                        )
                    })
            })
            .collect::<Result<Vec<_>, _>>()?;

        let limits = BuildLimits {
            cancellation: cancellation.clone(),
            ..Default::default()
        };
        // Counted while they are built, because all of them together could fill the memory.
        let mut triangles = 0;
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
                let solid = build_solid_within(&shape, &limits).map_err(|error| {
                    change.error_with(
                        ErrorCode::InvalidShape,
                        format!("{}{error}", shape_prefix(&error.path)),
                    )
                })?;
                triangles += solid.triangles.len();
                check_triangles(triangles)?;
                Ok(Some(Form::new(recipe.clone(), solid)))
            })
            .collect()
    }

    /// Tells whether a part already has this recipe as its own, so there is nothing to build.
    fn has_recipe(&self, index: usize, recipe: &Value) -> bool {
        self.parts
            .get(index)
            .is_some_and(|part| part.same_as.is_none() && *part.recipe == *recipe)
    }

    /// Reflects the new recipe of a part that was a copy until its original was deleted.
    fn keep_mirror(&self, index: usize, form: Form) -> Form {
        match self.parts.get(index) {
            Some(part) if part.same_as.is_none() && part.mirror != Mirror::default() => {
                form.reflected(part.mirror)
            }
            _ => form,
        }
    }

    /// Gives every copy the form of its original, if it does not have it already.
    fn copy_forms(&self, entries: &[Entry], forms: &mut [Option<Form>]) -> Result<(), SceneError> {
        let originals = find_originals(entries);
        let mut order: Vec<usize> = (0..entries.len()).collect();
        // A copy may have copies too, so each one goes after its original.
        order.sort_by_key(|&index| {
            std::iter::successors(originals[index], |&original| originals[original]).count()
        });
        let mut triangles = forms
            .iter()
            .flatten()
            .map(|form| form.solid.triangles.len())
            .sum();
        for index in order {
            let (Some(original), Some(copy)) = (originals[index], &entries[index].same_as) else {
                continue;
            };
            let current = self.parts.get(index);
            let is_up_to_date = |mesh_id: u64, mirror: Mirror| {
                current.is_some_and(|part| {
                    part.mesh_id == mesh_id && part.mirror == mirror.join(copy.mirror)
                })
            };
            let form = match (&forms[original], self.parts.get(original)) {
                (Some(form), _) if !is_up_to_date(form.mesh_id, form.mirror) => {
                    form.reflected(copy.mirror)
                }
                (None, Some(part)) if !is_up_to_date(part.mesh_id, part.mirror) => {
                    part.form().reflected(copy.mirror)
                }
                _ => continue,
            };
            triangles += form.solid.triangles.len();
            check_triangles(triangles)?;
            forms[index] = Some(form);
        }
        Ok(())
    }

    /// Lists the parts that follow one with a new size, except the ones in the request.
    fn find_followers(&self, parts: &[Part], groups: &Groups, targets: &[usize]) -> Vec<Follower> {
        let size = |part: &Part| Extent::from(part.recipe_bounds).size;
        let mut found: Vec<usize> = (0..self.parts.len())
            .filter(|&index| size(&parts[index]) != size(&self.parts[index]))
            .flat_map(|index| groups.members(index).into_iter().skip(1))
            .collect();
        found.sort_unstable();
        found.dedup();
        found.retain(|&index| {
            !targets.contains(&index) && size(&parts[index]) == size(&self.parts[index])
        });
        found
            .into_iter()
            .filter_map(|index| {
                Some(Follower {
                    part_id: parts[index].id.clone(),
                    alias: parts[index].alias.clone(),
                    follows: parts[groups.base(index)?].alias.clone(),
                    size: Extent::from(parts[index].bounds()).size,
                })
            })
            .collect()
    }

    /// Moves, turns or scales a part from a JSON request. The ones that follow it go with it.
    pub fn transform_part(&mut self, json: &str) -> Result<ChangedParts, SceneError> {
        self.transform_part_unless(json, &Cancellation::default())
    }

    /// Like `transform_part`, but another thread can cancel it.
    pub(crate) fn transform_part_unless(
        &mut self,
        json: &str,
        cancellation: &Cancellation,
    ) -> Result<ChangedParts, SceneError> {
        let request = read_transform(json)?;
        let index = self.find_index(&request.part)?;
        let mut parts = self.parts.clone();
        transform(&mut parts, &Groups::of(&self.parts), index, &request);
        self.replace_parts(parts, &[index], Vec::new(), cancellation)
    }

    /// Finds the parts that `transform_part` would move and where to, without changing anything.
    ///
    /// It does not look for warnings, so it is fast enough to follow the mouse.
    pub fn preview_transform(&self, json: &str) -> Result<Vec<PartPose>, SceneError> {
        let request = read_transform(json)?;
        let index = self.find_index(&request.part)?;
        let mut parts = self.parts.clone();
        transform(&mut parts, &Groups::of(&self.parts), index, &request);
        Ok(parts
            .iter()
            .zip(&self.parts)
            .filter(|(part, old)| part.frame != old.frame)
            .map(|(part, _)| PartPose {
                part_id: part.id.clone(),
                pose: part.frame.pose(),
            })
            .collect())
    }

    /// Changes the list of parts, and reports the ones sent and the ones that moved.
    pub(crate) fn replace_parts(
        &mut self,
        mut parts: Vec<Part>,
        sent: &[usize],
        followers: Vec<Follower>,
        cancellation: &Cancellation,
    ) -> Result<ChangedParts, SceneError> {
        check_model(&parts)?;
        for part in &mut parts {
            let old = self.parts.iter().find(|old| old.id == part.id);
            if old.is_some_and(|old| part.has_moved(old)) {
                part.surface = Arc::default();
            }
        }
        let needs_check = parts.len() != self.parts.len()
            || parts
                .iter()
                .zip(&self.parts)
                .any(|(part, old)| part.needs_check(old));
        let warnings = if needs_check {
            check_parts(&parts, cancellation)
        } else {
            self.warnings.clone()
        };
        if cancellation.is_cancelled() {
            return Err(SceneError::cancelled());
        }
        let next = Self { parts, warnings };
        let changed = next.report_changes(self, sent, followers);
        *self = next;
        Ok(changed)
    }

    /// Tells how this model is different from an older one. The parts in `sent` always go first.
    pub(crate) fn report_changes(
        &self,
        old: &Self,
        sent: &[usize],
        followers: Vec<Follower>,
    ) -> ChangedParts {
        let old_parts: HashMap<&str, &Part> =
            old.parts.iter().map(|part| (&*part.id, part)).collect();
        let old_part = |index: usize| old_parts.get(&*self.parts[index].id);
        let bounds: Vec<Bounds> = self.parts.iter().map(Part::bounds).collect();
        let also_changed = (0..self.parts.len())
            .filter(|index| !sent.contains(index))
            .filter(|&index| {
                old_part(index).is_none_or(|old| self.parts[index].looks_different(old))
            });
        let summaries: Vec<PartSummary> = sent
            .iter()
            .copied()
            .chain(also_changed)
            .map(|index| {
                let part = &self.parts[index];
                PartSummary {
                    part_id: part.id.clone(),
                    name: part.name.clone(),
                    alias: part.alias.clone(),
                    extent: bounds[index].into(),
                    pose: part.frame.pose(),
                    own_rotation: part.adjustment.rotation,
                    own_scale: part.adjustment.scale,
                    follows: base_of(part).map(str::to_owned),
                    is_adjusted: !part.adjustment.is_like(&Adjustment::default()),
                    material: part.material.clone(),
                    is_visible: part.is_visible,
                    mirror: part.mirror,
                    mesh_id: part.mesh_id,
                    mesh_changed: old_part(index).is_none_or(|old| old.mesh_id != part.mesh_id),
                }
            })
            .collect();
        let ids: Vec<&str> = summaries.iter().map(|part| &*part.part_id).collect();
        let (requested, moved) = ids.split_at(sent.len());
        let (warnings, warnings_left_out) =
            limit_warnings(self.warnings.clone(), [requested, moved]);
        ChangedParts {
            parts: summaries,
            order: self.parts.iter().map(|part| part.id.clone()).collect(),
            followers,
            model: join_bounds(&bounds).into(),
            warnings,
            warnings_left_out,
        }
    }

    /// Tells whether both have the same parts, with nothing that can be changed different.
    pub fn is_like(&self, other: &Self) -> bool {
        self.parts.len() == other.parts.len()
            && self
                .parts
                .iter()
                .zip(&other.parts)
                .all(|(part, other)| part.is_like(other))
    }

    /// Names the parts that someone changed or deleted since an older model.
    ///
    /// The ones that only moved with their base are not there.
    pub fn changes_since(&self, old: &Self) -> PartChanges {
        let is_same = |part: &Part, parts: &[Part]| {
            let same = parts.iter().find(|other| other.id == part.id);
            same.is_some_and(|other| other.is_like(part))
        };
        let names = |parts: &[Part], is_named: &dyn Fn(&Part) -> bool| {
            let named = parts.iter().filter(|part| is_named(part));
            named.map(|part| part.name.clone()).collect()
        };
        PartChanges {
            changed: names(&self.parts, &|part| !is_same(part, &old.parts)),
            deleted: names(&old.parts, &|part| {
                self.parts.iter().all(|other| other.id != part.id)
            }),
        }
    }

    /// Deletes a part. The ones placed on it stay where they are, without a base.
    ///
    /// Its copies keep the recipe. The first one becomes the original of the others.
    pub fn delete_part(&mut self, reference: &str) -> Result<ChangedParts, SceneError> {
        self.delete_part_at(self.find_index(reference)?, &Cancellation::default())
    }

    pub(crate) fn delete_part_at(
        &mut self,
        index: usize,
        cancellation: &Cancellation,
    ) -> Result<ChangedParts, SceneError> {
        let mut parts = self.parts.clone();
        let part = parts.remove(index);
        inherit_copies(&mut parts, &part);
        let deleted = Base::Part(part.id);
        for part in &mut parts {
            if part
                .place
                .as_ref()
                .is_some_and(|place| place.base == deleted)
            {
                part.detach();
            }
        }
        // The turn went through degrees, so the last digit of a position may be another one.
        let groups = Groups::of(&parts);
        place_parts(&mut parts, &groups);
        self.replace_parts(parts, &[], Vec::new(), cancellation)
    }

    pub(crate) fn find_index(&self, reference: &str) -> Result<usize, SceneError> {
        find_entry(&self.entries(), reference).map_err(|problem| SceneError {
            code: ErrorCode::UnknownPart,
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
                same_as: part.same_as.clone(),
                place: part.place.clone(),
                material: part.material.clone(),
            })
            .collect()
    }
}

/// Gives the copies of a deleted part another original.
fn inherit_copies(parts: &mut [Part], deleted: &Part) {
    let mut heir = deleted.same_as.clone();
    for part in parts {
        let Some(copy) = part.same_as.as_mut().filter(|copy| copy.part == deleted.id) else {
            continue;
        };
        if let Some(heir) = &heir {
            copy.part.clone_from(&heir.part);
            copy.mirror = copy.mirror.join(heir.mirror);
            continue;
        }
        // Reflecting back gives the shape that was deleted, which is what the others copy.
        heir = Some(CopyOf {
            part: part.id.clone(),
            mirror: copy.mirror,
        });
        part.same_as = None;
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
        targets.push(target.map_err(|(code, problem)| change.error_with(code, problem))?);
    }
    Ok(targets)
}

fn find_changed(
    entries: &[Entry],
    targets: &[usize],
    reference: &str,
) -> Result<usize, (ErrorCode, String)> {
    let target = find_entry(entries, reference).map_err(|problem| {
        let problem = format!("part_id: {problem}. To create a part, use \"name\" instead");
        (ErrorCode::UnknownPart, problem)
    })?;
    if let Some(first) = targets.iter().position(|other| *other == target) {
        return Err((
            ErrorCode::InvalidRequest,
            format!("part_id: parts[{first}] already changes this part. Send it once"),
        ));
    }
    Ok(target)
}

fn new_entry(
    entries: &[Entry],
    old_count: usize,
    targets: &[usize],
    name: &str,
) -> Result<Entry, (ErrorCode, String)> {
    let alias =
        alias_of(name).map_err(|problem| (ErrorCode::InvalidName, format!("name: {problem}")))?;
    if let Some(owner) = entries.iter().position(|entry| entry.alias == alias) {
        if let Some(first) = targets
            .iter()
            .position(|target| *target == owner && owner >= old_count)
        {
            return Err((
                ErrorCode::InvalidName,
                format!("name: parts[{first}] already uses the alias {alias:?}. Use another name"),
            ));
        }
        let id = &entries[owner].id;
        return Err((
            ErrorCode::InvalidName,
            format!(
                "name: the alias {alias:?} is already used by {id}. \
                 Use \"part_id\": {id:?} to change that part, or another name to create one"
            ),
        ));
    }
    let id = new_id(|id| entries.iter().any(|entry| entry.id == id)).map_err(|error| {
        (
            ErrorCode::EngineStopped,
            format!("could not make an ID: {error}"),
        )
    })?;
    Ok(Entry {
        id,
        name: name.trim().to_owned(),
        alias,
        same_as: None,
        place: None,
        material: Material::default(),
    })
}

fn find_entry(entries: &[Entry], reference: &str) -> Result<usize, String> {
    let keys = entries.iter().map(|entry| (&*entry.id, &*entry.alias));
    find_reference(keys, reference).ok_or_else(|| {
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

/// Finds which ID and alias a reference means. It can be written like the name of the part.
fn find_reference<'a>(
    mut keys: impl Iterator<Item = (&'a str, &'a str)> + Clone,
    reference: &str,
) -> Option<usize> {
    let exact = keys
        .clone()
        .position(|(id, alias)| id == reference || alias == reference);
    exact.or_else(|| {
        let meant = meant_alias(reference)?;
        keys.position(|(_, alias)| alias == meant)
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
    let bases = {
        let ids: Vec<&str> = entries.iter().map(|entry| entry.id.as_str()).collect();
        let places: Vec<_> = entries.iter().map(|entry| entry.place.as_ref()).collect();
        find_bases(&ids, &places)
    };
    reject_circles(entries, changes, targets, &bases, |circle| {
        format!(
            "place: the parts follow each other in a circle: {circle}. \
             Place one of them on \"ground\" or on a part outside the circle"
        )
    })
}

fn set_materials(
    entries: &mut [Entry],
    changes: &[Change],
    targets: &[usize],
) -> Result<(), SceneError> {
    for (change, &target) in changes.iter().zip(targets) {
        let Some(material) = change.material else {
            continue;
        };
        let entry = &mut entries[target];
        entry.material = entry
            .material
            .with_nested(material)
            .map_err(|problem| change.error(problem))?;
    }
    Ok(())
}

/// Reads every `same_as`, which may name parts of the same request in any order.
fn set_originals(
    entries: &mut [Entry],
    changes: &[Change],
    targets: &[usize],
) -> Result<(), SceneError> {
    for (change, &target) in changes.iter().zip(targets) {
        if change.recipe.is_some() {
            entries[target].same_as = None;
        }
        let Some(reference) = change.same_as else {
            continue;
        };
        let original = find_entry(entries, reference)
            .map_err(|problem| change.error(format!("same_as: {problem}")))?;
        let mirror = change
            .mirror
            .map_or(Ok(Mirror::default()), Mirror::read)
            .map_err(|problem| change.error(problem))?;
        entries[target].same_as = Some(CopyOf {
            part: entries[original].id.clone(),
            mirror,
        });
    }
    let originals = find_originals(entries);
    reject_circles(entries, changes, targets, &originals, |circle| {
        format!(
            "same_as: the parts copy each other in a circle: {circle}. \
             Give one of them its own \"shape\""
        )
    })
}

/// Finds which part each one copies, if any.
fn find_originals(entries: &[Entry]) -> Vec<Option<usize>> {
    let indices: HashMap<&str, usize> = entries
        .iter()
        .enumerate()
        .map(|(index, entry)| (entry.id.as_str(), index))
        .collect();
    entries
        .iter()
        .map(|entry| indices.get(entry.same_as.as_ref()?.part.as_str()).copied())
        .collect()
}

fn reject_circles(
    entries: &[Entry],
    changes: &[Change],
    targets: &[usize],
    bases: &[Option<usize>],
    describe: impl Fn(&str) -> String,
) -> Result<(), SceneError> {
    let Some(circle) = find_circle(bases, targets) else {
        return Ok(());
    };
    let first = targets.iter().position(|target| *target == circle[0]);
    let names: Vec<&str> = circle
        .iter()
        .map(|&index| entries[index].alias.as_str())
        .collect();
    Err(changes[first.unwrap_or(0)].error(describe(&names.join(" -> "))))
}

/// The part it follows. The ground does not turn or scale, so it counts as none.
fn base_of(part: &Part) -> Option<&str> {
    match &part.place.as_ref()?.base {
        Base::Ground => None,
        Base::Part(id) => Some(id),
    }
}

/// Updates a part, or adds it at the end. A new part always has a form.
///
/// Tells whether an existing part has a new place.
fn apply(parts: &mut Vec<Part>, index: usize, entry: Entry, form: Option<Form>) -> bool {
    let Some(part) = parts.get_mut(index) else {
        parts.extend(form.map(|form| Part {
            id: entry.id,
            name: entry.name,
            alias: entry.alias,
            recipe: form.recipe,
            same_as: entry.same_as,
            mirror: form.mirror,
            mesh_id: form.mesh_id,
            mesh: form.mesh,
            solid: form.solid,
            recipe_bounds: form.bounds,
            place: entry.place,
            adjustment: Adjustment::default(),
            material: entry.material,
            is_visible: true,
            frame: Frame::model(),
            surface: Arc::default(),
        }));
        return false;
    };
    part.same_as = entry.same_as;
    part.material = entry.material;
    if let Some(form) = form {
        part.set_form(form);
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
