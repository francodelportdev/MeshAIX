use std::collections::HashMap;

use meshaix_geometry::{Bounds, Matrix, rotate, rotation_matrix};

use crate::Part;
use crate::place::{Base, Place};
use crate::pose::{Frame, Point, add};

const FLOOR_BOUNDS: Bounds = Bounds {
    min: [0.0; 3],
    max: [0.0; 3],
};

/// Finds the first of `starts` that leads back to itself, and the way there.
///
/// `bases` holds what each part depends on, such as the part it is placed on.
pub fn find_circle(bases: &[Option<usize>], starts: &[usize]) -> Option<Vec<usize>> {
    starts.iter().find_map(|&start| {
        let mut circle = vec![start];
        let mut current = bases[start];
        // A circle that does not include the start would never end.
        while let Some(part) = current.filter(|_| circle.len() <= bases.len()) {
            circle.push(part);
            if part == start {
                return Some(circle);
            }
            current = bases[part];
        }
        None
    })
}

/// Places every part again, each one after its base. There must be no circles.
pub fn place_parts(parts: &mut [Part]) {
    let bases = find_part_bases(parts);
    let mut is_placed = vec![false; parts.len()];
    for start in 0..parts.len() {
        let mut waiting = Vec::new();
        let mut current = Some(start);
        while let Some(part) = current.filter(|part| !is_placed[*part]) {
            is_placed[part] = true;
            waiting.push(part);
            current = bases[part];
        }
        for part in waiting.into_iter().rev() {
            parts[part].frame = match bases[part].map(|base| &parts[base]) {
                None => frame_in_base(&parts[part], &FLOOR_BOUNDS),
                Some(base) => base
                    .frame
                    .join(&frame_in_base(&parts[part], &base.recipe_bounds)),
            };
        }
    }
}

/// Finds where a part goes in the recipe coordinates of its base.
///
/// Scaling keeps the point that touches the base, so a new recipe still touches it.
fn frame_in_base(part: &Part, base: &Bounds) -> Frame {
    let adjustment = &part.adjustment;
    let rotation = rotation_matrix(adjustment.rotation);
    let start = part.place.as_ref().map_or_else(Default::default, |place| {
        place_origin(
            place,
            &part.recipe_bounds,
            base,
            &rotation,
            adjustment.scale,
        )
    });
    Frame {
        position: add(start, adjustment.shift),
        rotation,
        scale: adjustment.scale,
    }
}

/// Finds where a place leaves the origin of a part that was turned and scaled.
pub fn place_origin(
    place: &Place,
    part: &Bounds,
    base: &Bounds,
    rotation: &Matrix,
    scale: f64,
) -> Point {
    let kept = rotate(rotation, place.contact(part)).map(|value| value * (1.0 - scale));
    add(place.position(part, base), kept)
}

/// The frame a part is placed in, which is the model if it does not follow another part.
pub fn base_frame(parts: &[Part], index: usize) -> Frame {
    find_part_bases(parts)[index].map_or_else(Frame::model, |base| parts[base].frame.clone())
}

/// Sorts parts so each one comes after the ones it follows.
pub fn sort_bases_first(parts: &[Part], indices: &mut [usize]) {
    let bases = find_part_bases(parts);
    indices.sort_by_key(|&index| std::iter::successors(bases[index], |&base| bases[base]).count());
}

/// Lists a part and all the ones that follow it, directly or through others.
pub fn find_group(parts: &[Part], index: usize) -> Vec<usize> {
    let bases = find_part_bases(parts);
    let mut group = vec![index];
    let mut next = 0;
    while let Some(&base) = group.get(next) {
        group.extend((0..parts.len()).filter(|&part| bases[part] == Some(base)));
        next += 1;
    }
    group
}

/// Finds which part each one follows, if any.
pub fn find_part_bases(parts: &[Part]) -> Vec<Option<usize>> {
    let ids: Vec<&str> = parts.iter().map(|part| part.id.as_str()).collect();
    let places: Vec<Option<&Place>> = parts.iter().map(|part| part.place.as_ref()).collect();
    find_bases(&ids, &places)
}

/// Like `find_part_bases`, for parts that are not in the scene yet.
pub fn find_bases(ids: &[&str], places: &[Option<&Place>]) -> Vec<Option<usize>> {
    let indices: HashMap<&str, usize> = ids.iter().copied().zip(0..).collect();
    places
        .iter()
        .map(|place| match &place.as_ref()?.base {
            Base::Ground => None,
            Base::Part(id) => indices.get(id.as_str()).copied(),
        })
        .collect()
}
