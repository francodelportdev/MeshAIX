use std::collections::{HashMap, HashSet};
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
use crate::layout::{Groups, find_bases, find_circle, place_parts};
use crate::limits::{check_count, check_model, check_triangles};
use crate::place::{Base, read_place};
use crate::pose::{Frame, Point};
use crate::{Adjustment, CopyOf, ErrorCode, Material, Mirror, Part, Place, Scene, SceneError};

const AXES: [&str; 3] = ["x", "y", "z"];

/// How many shapes of a saved model are built, without counting the copies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Progress {
    pub built: usize,
    pub total: usize,
}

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

impl Scene {
    /// Lists what has to be stored to get this model back.
    pub fn to_saved(&self) -> SavedModel {
        SavedModel {
            parts: self.parts.iter().map(save_part).collect(),
            shapes: self.parts.iter().map(save_shape).collect(),
        }
    }

    /// Builds a model again from what was stored. Another thread can cancel it.
    ///
    /// It has no time limit, so what was made on a faster computer opens on a slower one.
    pub fn from_saved(
        saved: &SavedModel,
        cancellation: &Cancellation,
        on_progress: &dyn Fn(Progress),
    ) -> Result<Self, SceneError> {
        check_count(saved.parts.len())?;
        check_each(&saved.parts)?;
        let ids: Vec<&str> = saved.parts.iter().map(|part| &*part.id).collect();
        if !ids.iter().eq(saved.shapes.iter().map(|shape| &shape.id)) {
            return Err(invalid_model(
                "the parts and their shapes do not match".to_owned(),
            ));
        }
        let materials = read_each(&saved.parts, read_material)?;
        let copies = read_copies(saved, &ids)?;
        let places = read_places(saved, &ids)?;
        let forms = build_forms(saved, &copies, cancellation, on_progress)?;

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
        let groups = Groups::of(&parts);
        place_parts(&mut parts, &groups);
        check_model(&parts)?;
        let warnings = check_parts(&parts, cancellation);
        if cancellation.is_cancelled() {
            return Err(SceneError::cancelled());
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

fn invalid(part: &str, problem: impl fmt::Display) -> SceneError {
    invalid_model(format!("{part}: {problem}"))
}

fn invalid_model(problem: String) -> SceneError {
    SceneError::of_model(ErrorCode::InvalidProject, problem)
}

fn check_each(parts: &[SavedPart]) -> Result<(), SceneError> {
    let (mut ids, mut aliases) = (HashSet::new(), HashSet::new());
    for part in parts {
        let id = &*part.id;
        if !is_id(id) {
            return Err(invalid_model(format!("{id:?} is not an ID")));
        }
        if !ids.insert(id) {
            return Err(invalid(id, "two parts have this ID"));
        }
        alias_of(&part.name).map_err(|problem| invalid(id, format!("name: {problem}")))?;
        if !is_alias(&part.alias) {
            return Err(invalid(id, format!("{:?} is not an alias", part.alias)));
        }
        if part.transform.scale <= 0.0 {
            return Err(invalid(id, "transform: scale: must be more than 0"));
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
    read: impl Fn(&'a T) -> Result<U, SceneError>,
) -> Result<Vec<U>, SceneError> {
    items.iter().map(read).collect()
}

fn read_material(part: &SavedPart) -> Result<Material, SceneError> {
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

fn read_copies(saved: &SavedModel, ids: &[&str]) -> Result<Vec<Source>, SceneError> {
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

fn read_places(saved: &SavedModel, ids: &[&str]) -> Result<Vec<Option<Place>>, SceneError> {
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

fn check_circles(ids: &[&str], links: &[Option<usize>], field: &str) -> Result<(), SceneError> {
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
    on_progress: &dyn Fn(Progress),
) -> Result<Vec<Form>, SceneError> {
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
        time: Duration::MAX,
        cancellation: cancellation.clone(),
    };
    let mut progress = Progress {
        built: 0,
        total: shapes.iter().flatten().count(),
    };
    let mut forms: Vec<Option<Form>> = vec![None; shapes.len()];
    let mut triangles = 0;
    for (index, shape) in shapes.into_iter().enumerate() {
        let Some((recipe, shape)) = shape else {
            continue;
        };
        if cancellation.is_cancelled() {
            return Err(SceneError::cancelled());
        }
        on_progress(progress);
        let solid = build_solid_within(&shape, &limits).map_err(|error| {
            if cancellation.is_cancelled() {
                return SceneError::cancelled();
            }
            invalid(&saved.shapes[index].id, format!("shape: {error}"))
        })?;
        triangles += solid.triangles.len();
        check_triangles(triangles)?;
        let form = Form::new(recipe.clone(), solid);
        forms[index] = Some(form.reflected(sources[index].mirror));
        progress.built += 1;
    }
    on_progress(progress);
    copy_forms(sources, &mut forms, cancellation)?;
    let forms: Option<Vec<Form>> = forms.into_iter().collect();
    forms.ok_or_else(|| invalid_model("a copy has no original".to_owned()))
}

/// Gives every copy the form of its original.
fn copy_forms(
    sources: &[Source],
    forms: &mut [Option<Form>],
    cancellation: &Cancellation,
) -> Result<(), SceneError> {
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
        if cancellation.is_cancelled() {
            return Err(SceneError::cancelled());
        }
        let Some(form) = sources[index]
            .original
            .and_then(|original| forms[original].as_ref())
        else {
            continue;
        };
        triangles += form.solid.triangles.len();
        check_triangles(triangles)?;
        forms[index] = Some(form.reflected(sources[index].mirror));
    }
    Ok(())
}
