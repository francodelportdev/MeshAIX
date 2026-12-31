use meshaix_geometry::Bounds;

use crate::Part;
use crate::layout::{base_frame, find_group, find_part_bases, place_parts};
use crate::place::Base;
use crate::pose::{Frame, Point, add, subtract};
use crate::request::TransformRequest;

/// Turns, scales and moves a part, and with it the ones that follow it.
pub fn transform(parts: &mut [Part], index: usize, request: &TransformRequest) {
    if let Some(rotation) = request.rotation {
        // The turn is around the origin of the recipe, so that point must not move.
        let origin = parts[index].frame.position;
        let current = parts[index].adjustment.rotation;
        parts[index].adjustment.rotation = fill_axes(rotation, current);
        place_parts(parts);
        let moved = parts[index].frame.position;
        move_by(parts, index, subtract(origin, moved));
    }
    if let Some(percent) = request.scale {
        rescale(parts, index, percent / 100.0);
    }
    if let Some(position) = request.position {
        let current = parts[index].frame.position;
        move_by(
            parts,
            index,
            subtract(fill_axes(position, current), current),
        );
    }
}

/// Takes the axes that are missing from the current ones.
fn fill_axes(axes: [Option<f64>; 3], current: Point) -> Point {
    std::array::from_fn(|axis| axes[axis].unwrap_or(current[axis]))
}

/// Turns and scales a part so it looks as it did in `old`, although it has another base.
pub fn keep_look(parts: &mut [Part], index: usize, old: &Frame) {
    let (rotation, scale) = base_frame(parts, index).compensate(old);
    parts[index].adjustment.rotation = rotation;
    parts[index].adjustment.scale = scale;
    place_parts(parts);
}

/// Scales a base again after placing it somewhere else, as if it had been at 100 % before.
pub fn rescale_from_full_size(parts: &mut [Part], index: usize) {
    let scale = parts[index].adjustment.scale;
    parts[index].adjustment.scale = 1.0;
    place_parts(parts);
    rescale(parts, index, scale);
}

/// Moves the whole group of a part until its lowest point touches the floor.
pub fn move_to_floor(parts: &mut [Part], index: usize) {
    let bases = find_part_bases(parts);
    let root = std::iter::successors(Some(index), |&part| bases[part])
        .last()
        .unwrap_or(index);
    let height = group_bounds(parts, root).min[2];
    move_by(parts, root, [0.0, 0.0, -height]);
}

/// Scales a part around the point that must not move.
fn rescale(parts: &mut [Part], index: usize, scale: f64) {
    let follows_part = parts[index]
        .place
        .as_ref()
        .is_some_and(|place| place.base != Base::Ground);
    if follows_part {
        // Placing already keeps the point that touches the base.
        parts[index].adjustment.scale = scale;
        place_parts(parts);
        return;
    }
    let fixed = bottom_center(&group_bounds(parts, index));
    let own_point = parts[index].frame.undo(fixed);
    parts[index].adjustment.scale = scale;
    place_parts(parts);
    let moved = parts[index].frame.apply(own_point);
    move_by(parts, index, subtract(fixed, moved));
}

/// Moves a part by a distance in the model.
fn move_by(parts: &mut [Part], index: usize, distance: Point) {
    let shift = base_frame(parts, index).undo_direction(distance);
    let adjustment = &mut parts[index].adjustment;
    adjustment.shift = add(adjustment.shift, shift);
    place_parts(parts);
}

fn group_bounds(parts: &[Part], index: usize) -> Bounds {
    Bounds::around(
        find_group(parts, index)
            .into_iter()
            .flat_map(|member| parts[member].model_points()),
    )
}

fn bottom_center(bounds: &Bounds) -> Point {
    let Bounds { min, max } = bounds;
    [(min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0, min[2]]
}
