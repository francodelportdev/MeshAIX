use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use meshaix_geometry::{BuildLimits, Cancellation, build_solid_within, read_shape};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::alias::{FLOOR, alias_of, is_alias};
use crate::checks::check_parts;
use crate::form::Form;
use crate::id::is_id;
use crate::layout::{find_bases, find_circle, place_parts};
use crate::place::{Base, read_place};
use crate::pose::{Frame, Point};
use crate::{Adjustment, CopyOf, Material, Mirror, Part, Place, Scene};

/// The most parts in a saved model.
const MAX_PARTS: usize = 2_000;
/// The most triangles in a saved model, counting every copy.
const MAX_TRIANGLES: usize = 2_000_000;
/// How far from the origin a model may reach, in meters. Beyond it, positions lose their precision.
const MAX_DISTANCE: f64 = 1e9;
/// Longer than when a part is made, because this computer may be slower than the one that made it.
const MAX_BUILD_TIME: Duration = Duration::from_secs(30);
const AXES: [&str; 3] = ["x", "y", "z"];

/// What has to be stored to get the same model back. The rest is calculated from it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedModel {
    pub parts: Vec<SavedPart>,
    /// One for each part, in the same order.
    pub shapes: Vec<SavedShape>,
}

/// The names of a part and what was changed by hand.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedPart {
    pub id: String,
    pub name: String,
    pub alias: String,
    pub visible: bool,
    /// As in `set_material`, with every field.
    pub material: Map<String, Value>,
    pub transform: SavedTransform,
}

/// How a part was moved, turned and scaled, in the units of `Adjustment`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedTransform {
    pub shift: Point,
    pub rotation: Point,
    pub scale: f64,
}

/// The recipe of a part and where it goes, written as in `set_parts` but with IDs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedShape {
    pub id: String,
    /// Missing in a copy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same_as: Option<String>,
    /// Also in a part with its own recipe, if it was a copy until its original was deleted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mirror: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<Value>,
}

/// Why a saved model cannot be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RestoreError {
    /// It says something that a model cannot have.
    Invalid(String),
    TooLarge(String),
    Cancelled,
}

impl fmt::Display for RestoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(problem) | Self::TooLarge(problem) => f.write_str(problem),
            Self::Cancelled => f.write_str("it was cancelled"),
        }
    }
}

impl Error for RestoreError {}

impl Scene {
    /// Lists what has to be stored to get this model back.
    ///
    /// Fails if `from_saved` would reject it, so a file that cannot be opened is never written.
    pub fn to_saved(&self) -> Result<SavedModel, RestoreError> {
        check_count(self.parts.len())?;
        check_triangles(self.parts.iter().map(|part| part.solid.triangles.len()))?;
        check_distances(&self.parts)?;
        let saved = SavedModel {
            parts: self.parts.iter().map(save_part).collect(),
            shapes: self.parts.iter().map(save_shape).collect(),
        };
        check_names(&saved.parts)?;
        Ok(saved)
    }

    /// Builds a model again from what was stored. Another thread can cancel it.
    pub fn from_saved(
        saved: &SavedModel,
        cancellation: &Cancellation,
    ) -> Result<Self, RestoreError> {
        check_count(saved.parts.len())?;
        check_names(&saved.parts)?;
        let ids: Vec<&str> = saved.parts.iter().map(|part| &*part.id).collect();
        if !ids.iter().eq(saved.shapes.iter().map(|shape| &shape.id)) {
            return Err(RestoreError::Invalid(
                "the parts and their shapes do not match".to_owned(),
            ));
        }
        let materials = read_each(&saved.parts, read_material)?;
        let copies = read_copies(saved, &ids)?;
        let places = read_places(saved, &ids)?;
        let forms = build_forms(saved, &copies, cancellation)?;

        let mut parts: Vec<Part> = saved
            .parts
            .iter()
            .zip(forms)
            .zip(materials)
            .zip(copies.into_iter().zip(places))
            .map(|(((part, form), material), (copy, place))| Part {
                id: part.id.clone(),
                name: part.name.clone(),
                alias: part.alias.clone(),
                recipe: form.recipe,
                same_as: copy.same_as,
                mirror: form.mirror,
                mesh_id: form.mesh_id,
                mesh: form.mesh,
                solid: form.solid,
                recipe_bounds: form.bounds,
                place,
                adjustment: Adjustment {
                    shift: part.transform.shift,
                    rotation: part.transform.rotation,
                    scale: part.transform.scale,
                },
                material,
                is_visible: part.visible,
                frame: Frame::model(),
                surface: Arc::default(),
            })
            .collect();
        place_parts(&mut parts);
        check_distances(&parts)?;
        let warnings = check_parts(&parts, cancellation);
        if cancellation.is_cancelled() {
            return Err(RestoreError::Cancelled);
        }
        Ok(Self { parts, warnings })
    }
}

fn save_part(part: &Part) -> SavedPart {
    let Material {
        color,
        metallic,
        roughness,
    } = &part.material;
    let Adjustment {
        shift,
        rotation,
        scale,
    } = part.adjustment;
    SavedPart {
        id: part.id.clone(),
        name: part.name.clone(),
        alias: part.alias.clone(),
        visible: part.is_visible,
        material: Map::from_iter([
            ("color".to_owned(), json!(color)),
            ("metallic".to_owned(), json!(metallic)),
            ("roughness".to_owned(), json!(roughness)),
        ]),
        transform: SavedTransform {
            shift,
            rotation,
            scale,
        },
    }
}

fn save_shape(part: &Part) -> SavedShape {
    let mirror = part
        .same_as
        .as_ref()
        .map_or(part.mirror, |copy| copy.mirror);
    SavedShape {
        id: part.id.clone(),
        shape: part.same_as.is_none().then(|| (*part.recipe).clone()),
        same_as: part.same_as.as_ref().map(|copy| copy.part.clone()),
        mirror: (!mirror.is_none()).then(|| json!(mirror)),
        place: part.place.as_ref().map(save_place),
    }
}

fn save_place(place: &Place) -> Value {
    let base = match &place.base {
        Base::Ground => FLOOR,
        Base::Part(id) => id,
    };
    let align: Map<String, Value> = AXES
        .iter()
        .zip(place.align)
        .map(|(axis, align)| ((*axis).to_owned(), json!(align.name())))
        .collect();
    json!({ "to": base, "align": align, "offset": place.offset })
}

fn invalid(part: &str, problem: impl fmt::Display) -> RestoreError {
    RestoreError::Invalid(format!("{part}: {problem}"))
}

fn check_count(parts: usize) -> Result<(), RestoreError> {
    if parts > MAX_PARTS {
        return Err(RestoreError::TooLarge(format!(
            "the model has {parts} parts, and the limit is {MAX_PARTS}"
        )));
    }
    Ok(())
}

fn check_triangles(counts: impl Iterator<Item = usize>) -> Result<(), RestoreError> {
    let triangles = counts.fold(0, usize::saturating_add);
    if triangles > MAX_TRIANGLES {
        return Err(RestoreError::TooLarge(format!(
            "the model has {triangles} triangles or more, and the limit is {MAX_TRIANGLES}"
        )));
    }
    Ok(())
}

/// Numbers too big to calculate with would break the view and the checks.
fn check_distances(parts: &[Part]) -> Result<(), RestoreError> {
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
            return Err(invalid(&part.id, "its position, turn or size is not valid"));
        }
    }
    Ok(())
}

fn check_names(parts: &[SavedPart]) -> Result<(), RestoreError> {
    let (mut ids, mut aliases) = (HashSet::new(), HashSet::new());
    for part in parts {
        let id = &*part.id;
        if !is_id(id) {
            return Err(RestoreError::Invalid(format!("{id:?} is not an ID")));
        }
        if !ids.insert(id) {
            return Err(invalid(id, "two parts have this ID"));
        }
        alias_of(&part.name).map_err(|problem| invalid(id, format!("name: {problem}")))?;
        if !is_alias(&part.alias) {
            return Err(invalid(id, format!("{:?} is not an alias", part.alias)));
        }
        if !aliases.insert(&*part.alias) {
            let problem = format!("another part has the alias {:?}", part.alias);
            return Err(invalid(id, problem));
        }
    }
    Ok(())
}

fn read_each<'a, T, U>(
    items: &'a [T],
    read: impl Fn(&'a T) -> Result<U, RestoreError>,
) -> Result<Vec<U>, RestoreError> {
    items.iter().map(read).collect()
}

fn read_material(part: &SavedPart) -> Result<Material, RestoreError> {
    if part.material.len() != 3 {
        let problem = "material: needs \"color\", \"metallic\" and \"roughness\", and nothing else";
        return Err(invalid(&part.id, problem));
    }
    for field in ["color", "metallic", "roughness"] {
        if !part.material.contains_key(field) {
            let problem = format!("material: {field}: missing field");
            return Err(invalid(&part.id, problem));
        }
    }
    Material::default()
        .with(&part.material)
        .map_err(|problem| invalid(&part.id, format!("material: {problem}")))
}

/// Where the shape of a part comes from.
struct Source {
    same_as: Option<CopyOf>,
    /// The index of the original, in a copy.
    original: Option<usize>,
    mirror: Mirror,
}

fn read_copies(saved: &SavedModel, ids: &[&str]) -> Result<Vec<Source>, RestoreError> {
    let indices: HashMap<&str, usize> = ids.iter().copied().zip(0..).collect();
    let sources = read_each(&saved.shapes, |shape| {
        let mirror = shape
            .mirror
            .as_ref()
            .map_or(Ok(Mirror::default()), Mirror::read)
            .map_err(|problem| invalid(&shape.id, problem))?;
        let (same_as, original) = match (&shape.shape, &shape.same_as) {
            (Some(_), None) => (None, None),
            (None, Some(part)) => {
                let index = indices.get(&**part).copied();
                let index = index
                    .ok_or_else(|| invalid(&shape.id, format!("same_as: no part {part:?}")))?;
                let part = part.clone();
                (Some(CopyOf { part, mirror }), Some(index))
            }
            _ => {
                let problem = "needs either \"shape\" or \"same_as\"";
                return Err(invalid(&shape.id, problem));
            }
        };
        Ok(Source {
            same_as,
            original,
            mirror,
        })
    })?;
    let originals: Vec<Option<usize>> = sources.iter().map(|source| source.original).collect();
    check_circles(ids, &originals, "same_as")?;
    Ok(sources)
}

fn read_places(saved: &SavedModel, ids: &[&str]) -> Result<Vec<Option<Place>>, RestoreError> {
    let known: HashSet<&str> = ids.iter().copied().collect();
    let places = read_each(&saved.shapes, |shape| {
        let find_part = |id: &str| {
            known
                .contains(id)
                .then(|| id.to_owned())
                .ok_or_else(|| format!("no part {id:?}"))
        };
        shape
            .place
            .as_ref()
            .map(|place| read_place(place, find_part))
            .transpose()
            .map_err(|problem| invalid(&shape.id, problem))
    })?;
    let references: Vec<Option<&Place>> = places.iter().map(Option::as_ref).collect();
    check_circles(ids, &find_bases(ids, &references), "place")?;
    Ok(places)
}

fn check_circles(ids: &[&str], links: &[Option<usize>], field: &str) -> Result<(), RestoreError> {
    let every_part: Vec<usize> = (0..ids.len()).collect();
    find_circle(links, &every_part).map_or(Ok(()), |circle| {
        let problem = format!("{field}: it depends on itself through other parts");
        Err(invalid(ids[circle[0]], problem))
    })
}

fn build_forms(
    saved: &SavedModel,
    sources: &[Source],
    cancellation: &Cancellation,
) -> Result<Vec<Form>, RestoreError> {
    // Reading every recipe is fast, so a wrong one is found before building any.
    let shapes = read_each(&saved.shapes, |saved| {
        let Some(recipe) = &saved.shape else {
            return Ok(None);
        };
        let shape =
            read_shape(recipe).map_err(|error| invalid(&saved.id, format!("shape: {error}")))?;
        Ok(Some((recipe, shape)))
    })?;
    let limits = BuildLimits {
        time: MAX_BUILD_TIME,
        cancellation: cancellation.clone(),
    };
    let mut forms: Vec<Option<Form>> = vec![None; shapes.len()];
    let mut triangles = 0;
    for (index, shape) in shapes.into_iter().enumerate() {
        let Some((recipe, shape)) = shape else {
            continue;
        };
        if cancellation.is_cancelled() {
            return Err(RestoreError::Cancelled);
        }
        let solid = build_solid_within(&shape, &limits).map_err(|error| {
            if cancellation.is_cancelled() {
                return RestoreError::Cancelled;
            }
            invalid(&saved.shapes[index].id, format!("shape: {error}"))
        })?;
        triangles += solid.triangles.len();
        check_triangles(std::iter::once(triangles))?;
        let form = Form::new(recipe.clone(), solid);
        forms[index] = Some(form.reflected(sources[index].mirror));
    }
    copy_forms(sources, &mut forms)?;
    let forms: Option<Vec<Form>> = forms.into_iter().collect();
    forms.ok_or_else(|| RestoreError::Invalid("a copy has no original".to_owned()))
}

/// Gives every copy the form of its original.
fn copy_forms(sources: &[Source], forms: &mut [Option<Form>]) -> Result<(), RestoreError> {
    let chain = |index: usize| {
        std::iter::successors(Some(index), |&current| sources[current].original)
            .collect::<Vec<usize>>()
    };
    let mut copies: Vec<(usize, usize)> = (0..sources.len())
        .map(|index| (chain(index).len(), index))
        .filter(|&(length, _)| length > 1)
        .collect();
    // A copy may have copies too, so each one goes after its original.
    copies.sort_unstable();

    let mut triangles: usize = forms
        .iter()
        .flatten()
        .map(|form| form.solid.triangles.len())
        .sum();
    for (_, index) in copies {
        let Some(form) = sources[index]
            .original
            .and_then(|original| forms[original].as_ref())
        else {
            continue;
        };
        triangles += form.solid.triangles.len();
        check_triangles(std::iter::once(triangles))?;
        forms[index] = Some(form.reflected(sources[index].mirror));
    }
    Ok(())
}
