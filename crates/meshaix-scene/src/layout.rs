use std::collections::HashMap;

use meshaix_geometry::Bounds;

use crate::Part;
use crate::place::{Base, Place};

const FLOOR_BOUNDS: Bounds = Bounds {
    min: [0.0; 3],
    max: [0.0; 3],
};

/// Finds the first of `starts` that ends up placed on itself, and the way back to it.
pub fn find_circle<'a>(
    ids: &[&'a str],
    places: &[Option<&'a Place>],
    starts: &[usize],
) -> Option<Vec<usize>> {
    let bases = find_bases(ids, places);
    starts.iter().find_map(|&start| {
        let mut circle = vec![start];
        let mut current = bases[start];
        // A circle that does not include the start would never end.
        while let Some(part) = current.filter(|_| circle.len() <= ids.len()) {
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
    let ids: Vec<&str> = parts.iter().map(|part| part.id.as_str()).collect();
    let places: Vec<Option<&Place>> = parts.iter().map(|part| part.place.as_ref()).collect();
    let bases = find_bases(&ids, &places);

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
            let base = bases[part].map_or(FLOOR_BOUNDS, |base| parts[base].bounds());
            let position = parts[part]
                .place
                .as_ref()
                .map(|place| place.position(&parts[part].recipe_bounds, &base));
            parts[part].position = position.unwrap_or(parts[part].position);
        }
    }
}

fn find_bases(ids: &[&str], places: &[Option<&Place>]) -> Vec<Option<usize>> {
    let indices: HashMap<&str, usize> = ids.iter().copied().zip(0..).collect();
    places
        .iter()
        .map(|place| match &place.as_ref()?.base {
            Base::Ground => None,
            Base::Part(id) => indices.get(id.as_str()).copied(),
        })
        .collect()
}
