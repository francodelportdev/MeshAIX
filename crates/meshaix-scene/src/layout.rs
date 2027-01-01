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

/// Which parts follow which. Valid while no part is added, deleted or placed on another one.
///
/// Found once for each change, because a large model asks for many groups.
pub struct Groups {
    bases: Vec<Option<usize>>,
    followers: Vec<Vec<usize>>,
}

impl Groups {
    /// Finds the groups of a model. There must be no circles.
    pub fn of(parts: &[Part]) -> Self {
        let ids: Vec<&str> = parts.iter().map(|part| part.id.as_str()).collect();
        let places: Vec<Option<&Place>> = parts.iter().map(|part| part.place.as_ref()).collect();
        let bases = find_bases(&ids, &places);
        let mut followers = vec![Vec::new(); parts.len()];
        for (part, base) in bases.iter().enumerate() {
            if let Some(base) = base {
                followers[*base].push(part);
            }
        }
        Self { bases, followers }
    }

    /// The part that another one follows, if any.
    pub fn base(&self, part: usize) -> Option<usize> {
        self.bases[part]
    }

    /// A part, then the one it follows, and so on up to one that follows none.
    pub fn with_bases(&self, part: usize) -> impl Iterator<Item = usize> {
        std::iter::successors(Some(part), |&part| self.bases[part])
    }

    /// A part and all the ones that follow it, directly or through others.
    pub fn members(&self, part: usize) -> Vec<usize> {
        let mut members = vec![part];
        let mut next = 0;
        while let Some(&base) = members.get(next) {
            members.extend(&self.followers[base]);
            next += 1;
        }
        members
    }

    /// How many parts the group of each one has, counting itself.
    pub fn sizes(&self) -> Vec<usize> {
        let mut sizes = vec![0; self.bases.len()];
        for part in 0..self.bases.len() {
            for base in self.with_bases(part) {
                sizes[base] += 1;
            }
        }
        sizes
    }

    /// Sorts parts so each one comes after the ones it follows.
    pub fn sort_bases_first(&self, parts: &mut [usize]) {
        parts.sort_by_cached_key(|&part| self.with_bases(part).count());
    }
}

/// Places every part again, each one after its base.
pub fn place_parts(parts: &mut [Part], groups: &Groups) {
    let mut is_placed = vec![false; parts.len()];
    for start in 0..parts.len() {
        let mut waiting = Vec::new();
        let mut current = Some(start);
        while let Some(part) = current.filter(|part| !is_placed[*part]) {
            is_placed[part] = true;
            waiting.push(part);
            current = groups.base(part);
        }
        for part in waiting.into_iter().rev() {
            parts[part].frame = match groups.base(part).map(|base| &parts[base]) {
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
pub fn base_frame(parts: &[Part], groups: &Groups, index: usize) -> Frame {
    groups
        .base(index)
        .map_or_else(Frame::model, |base| parts[base].frame.clone())
}

/// Finds which part each one follows, if any. The parts may not be in the scene yet.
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

#[cfg(test)]
mod tests {
    use super::Groups;
    use crate::Scene;

    #[test]
    fn finds_the_group_of_each_part() {
        let mut scene = Scene::default();
        let cube = r#""shape": { "op": "box", "size": [1, 1, 1] }"#;
        let parts = [
            format!(r#"{{ "name": "Lid", {cube}, "place": {{ "on": "chest" }} }}"#),
            format!(r#"{{ "name": "Chest", {cube} }}"#),
            format!(r#"{{ "name": "Knob", {cube}, "place": {{ "on": "lid" }} }}"#),
            format!(r#"{{ "name": "Lamp", {cube} }}"#),
            format!(r#"{{ "name": "Foot", {cube}, "place": {{ "to": "chest" }} }}"#),
        ];
        let request = format!(r#"{{ "parts": [{}] }}"#, parts.join(", "));
        scene.set_parts(&request).expect("parts");

        let groups = Groups::of(scene.parts());
        assert_eq!(groups.members(1), [1, 0, 4, 2]);
        assert_eq!(groups.members(3), [3]);
        assert_eq!(groups.sizes(), [2, 4, 1, 1, 1]);
        assert_eq!(groups.with_bases(2).collect::<Vec<_>>(), [2, 0, 1]);
        let mut order = vec![2, 0, 1, 3];
        groups.sort_bases_first(&mut order);
        assert_eq!(order, [1, 3, 0, 2]);
    }
}
