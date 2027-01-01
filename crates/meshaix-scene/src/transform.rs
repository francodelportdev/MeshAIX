use meshaix_geometry::Bounds;

use crate::Part;
use crate::layout::{Groups, base_frame, place_parts};
use crate::place::Base;
use crate::pose::{Frame, Point, add, subtract};
use crate::request::TransformRequest;

/// Turns, scales and moves a part, and with it the ones that follow it.
pub fn transform(parts: &mut [Part], groups: &Groups, index: usize, request: &TransformRequest) {
    if let Some(rotation) = request.rotation {
        // The turn is around the origin of the recipe, so that point must not move.
        let origin = parts[index].frame.position;
        let current = parts[index].adjustment.rotation;
        parts[index].adjustment.rotation = fill_axes(rotation, current);
        place_parts(parts, groups);
        let moved = parts[index].frame.position;
        move_by(parts, groups, index, subtract(origin, moved));
    }
    if let Some(percent) = request.scale {
        rescale(parts, groups, index, percent / 100.0);
    }
    if let Some(position) = request.position {
        let current = parts[index].frame.position;
        move_by(
            parts,
            groups,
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
pub fn keep_look(parts: &mut [Part], groups: &Groups, index: usize, old: &Frame) {
    let (rotation, scale) = base_frame(parts, groups, index).compensate(old);
    parts[index].adjustment.rotation = rotation;
    parts[index].adjustment.scale = scale;
    place_parts(parts, groups);
}

/// Scales a base again after placing it somewhere else, as if it had been at 100 % before.
pub fn rescale_from_full_size(parts: &mut [Part], groups: &Groups, index: usize) {
    let scale = parts[index].adjustment.scale;
    if scale == 1.0 {
        return;
    }
    parts[index].adjustment.scale = 1.0;
    place_parts(parts, groups);
    rescale(parts, groups, index, scale);
}

/// Moves the whole group of a part until its lowest point touches the floor.
pub fn move_to_floor(parts: &mut [Part], groups: &Groups, index: usize) {
    let root = groups.with_bases(index).last().unwrap_or(index);
    let height = group_bounds(parts, groups, root).min[2];
    move_by(parts, groups, root, [0.0, 0.0, -height]);
}

/// Scales a part around the point that must not move.
fn rescale(parts: &mut [Part], groups: &Groups, index: usize, scale: f64) {
    let follows_part = parts[index]
        .place
        .as_ref()
        .is_some_and(|place| place.base != Base::Ground);
    if follows_part {
        // Placing already keeps the point that touches the base.
        parts[index].adjustment.scale = scale;
        place_parts(parts, groups);
        return;
    }
    let fixed = bottom_center(&group_bounds(parts, groups, index));
    let own_point = parts[index].frame.undo(fixed);
    parts[index].adjustment.scale = scale;
    place_parts(parts, groups);
    let moved = parts[index].frame.apply(own_point);
    move_by(parts, groups, index, subtract(fixed, moved));
}

/// Moves a part by a distance in the model.
fn move_by(parts: &mut [Part], groups: &Groups, index: usize, distance: Point) {
    let shift = base_frame(parts, groups, index).undo_direction(distance);
    let adjustment = &mut parts[index].adjustment;
    adjustment.shift = add(adjustment.shift, shift);
    place_parts(parts, groups);
}

fn group_bounds(parts: &[Part], groups: &Groups, index: usize) -> Bounds {
    Bounds::around(
        groups
            .members(index)
            .into_iter()
            .flat_map(|member| parts[member].model_points()),
    )
}

fn bottom_center(bounds: &Bounds) -> Point {
    let Bounds { min, max } = bounds;
    [(min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0, min[2]]
}
