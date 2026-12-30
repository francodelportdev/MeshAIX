use meshaix_geometry::rotation_matrix;

use crate::Part;
use crate::layout::place_origin;
use crate::place::{Align, Base, Place};
use crate::pose::{Point, add, round_to, subtract};

/// Suggested numbers are whole micrometers.
const OFFSET_STEPS: f64 = 1e6;
/// A direction shorter than this share of the way is not worth mentioning.
const MIN_SHARE: f64 = 0.01;

const DIRECTIONS: [[&str; 2]; 3] = [
    ["left (-X)", "right (+X)"],
    ["to the front (-Y)", "to the back (+Y)"],
    ["down (-Z)", "up (+Z)"],
];

/// A way to fix a problem: moving a part with respect to another one.
pub struct Move {
    pub part: usize,
    pub base: usize,
    /// Meters in the model.
    way: Point,
}

impl Move {
    pub fn new(part: usize, base: usize, way: Point) -> Self {
        Self { part, base, way }
    }
}

/// What to send so a part moves.
pub enum Suggestion {
    Place(Place),
    /// The place is already right and the part was moved by hand, so it needs `transform_part`.
    Position(Point),
}

/// Finds the simplest `place` that leaves a part exactly where a move takes it.
pub fn suggest(parts: &[Part], fix: &Move) -> Suggestion {
    let [part, base] = [&parts[fix.part], &parts[fix.base]];
    let target = add(part.frame.position, fix.way);
    let target_in_base = base.frame.undo(target);
    let (rotation, scale) = base.frame.compensate(&part.frame);
    let rotation = rotation_matrix(rotation);
    let old = part
        .place
        .as_ref()
        .filter(|place| place.base == Base::Part(base.id.clone()));

    let with_align = |align: [Align; 3]| {
        let place = Place {
            base: Base::Part(base.id.clone()),
            align,
            offset: [0.0; 3],
        };
        let origin = place_origin(
            &place,
            &part.recipe_bounds,
            &base.recipe_bounds,
            &rotation,
            scale,
        );
        let offset = subtract(target_in_base, origin).map(|value| round_to(value, OFFSET_STEPS));
        Place { offset, ..place }
    };
    // The old sides go first, because they say what the part was meant to line up with.
    let sides = |axis: usize| {
        old.map(|place| place.align[axis]).into_iter().chain([
            Align::Center,
            Align::After,
            Align::Before,
            Align::Min,
            Align::Max,
        ])
    };
    let place = sides(0)
        .flat_map(|x| sides(1).flat_map(move |y| sides(2).map(move |z| [x, y, z])))
        .map(with_align)
        .min_by_key(|place| place.offset.iter().filter(|value| **value != 0.0).count());
    match place {
        Some(place) if old != Some(&place) => Suggestion::Place(place),
        _ => Suggestion::Position(target.map(|value| round_to(value, OFFSET_STEPS))),
    }
}

/// Writes a move as an instruction with the exact values to send.
pub fn describe_move(parts: &[Part], fix: &Move, suggestion: &Suggestion) -> String {
    let [part, base] = [fix.part, fix.base].map(|index| &parts[index].alias);
    let way = describe_way(fix.way);
    match suggestion {
        Suggestion::Place(place) => {
            format!(
                "To fix it, move '{part}' {way}, for example with \"place\": {}",
                write_place(place, base)
            )
        }
        Suggestion::Position(position) => format!(
            "To fix it, move '{part}' {way}. Its place is right but it was moved by hand, \
             so use transform_part with \"position\": {position:?}"
        ),
    }
}

/// Writes a distance and where it goes, such as `0.05 m down (-Z)`.
pub fn describe_way(way: Point) -> String {
    let longest = way
        .iter()
        .fold(0.0, |longest: f64, value| longest.max(value.abs()));
    let steps: Vec<String> = way
        .iter()
        .zip(DIRECTIONS)
        .filter(|(value, _)| value.abs() > longest * MIN_SHARE)
        .map(|(value, [negative, positive])| {
            let direction = if *value < 0.0 { negative } else { positive };
            format!("{} m {direction}", readable(value.abs()))
        })
        .collect();
    steps.join(" and ")
}

/// Keeps tenths of a millimeter, or more digits for very short distances.
fn readable(meters: f64) -> f64 {
    let steps = if meters >= 0.01 { 1e4 } else { 1e6 };
    round_to(meters, steps)
}

fn write_place(place: &Place, base: &str) -> String {
    let [_, _, z] = place.align;
    let rests = z == Align::After;
    let mut fields = vec![format!(
        "\"{}\": \"{base}\"",
        if rests { "on" } else { "to" }
    )];
    let sides: Vec<String> = ["x", "y", "z"]
        .into_iter()
        .zip(place.align)
        .filter(|(axis, side)| *side != Align::Center && !(rests && *axis == "z"))
        .map(|(axis, side)| format!("\"{axis}\": \"{}\"", side.name()))
        .collect();
    if !sides.is_empty() {
        fields.push(format!("\"align\": {{ {} }}", sides.join(", ")));
    }
    if place.offset != [0.0; 3] {
        let [x, y, z] = place.offset;
        fields.push(format!("\"offset\": [{x}, {y}, {z}]"));
    }
    format!("{{ {} }}", fields.join(", "))
}
