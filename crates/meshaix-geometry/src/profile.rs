use crate::lathe::{ProfileEnds, ProfilePoint, lathe};
use crate::{Contour, Solid};

/// Raises an outline along Z, centered at `z = 0`.
pub fn extrude(contour: &Contour, height: f64) -> Solid {
    let points = contour.points();
    let count = points.len() as u32;
    let top = height / 2.0;
    let positions = [-top, top]
        .iter()
        .flat_map(|z| points.iter().map(|[x, y]| [*x, *y, *z]))
        .collect();

    let caps = contour
        .triangles()
        .iter()
        .flat_map(|[a, b, c]| [[*a, *c, *b], [a + count, b + count, c + count]]);
    let sides = (0..count).flat_map(|start| {
        let end = (start + 1) % count;
        [
            [start, end, end + count],
            [start, end + count, start + count],
        ]
    });
    Solid {
        positions,
        triangles: caps.chain(sides).collect(),
    }
}

/// Turns an outline around Z. Its points are the distance to the axis and the height.
pub fn revolve(contour: &Contour, segments: u32) -> Solid {
    lathe(
        &separate_axis_points(contour.points()),
        ProfileEnds::Joined,
        segments,
    )
}

/// Prepares the points on the axis, where the whole turn collapses into one vertex.
fn separate_axis_points(points: &[ProfilePoint]) -> Vec<ProfilePoint> {
    let count = points.len();
    let is_on_axis = |index: usize| points[index % count][0] == 0.0;
    (0..count)
        .flat_map(|index| {
            let copies = match (is_on_axis(index + count - 1), is_on_axis(index + 1)) {
                _ if !is_on_axis(index) => 1,
                // Inside the solid, so no triangle uses it.
                (true, true) => 0,
                // The surface touches itself here, and sharing the vertex would join both sides.
                (false, false) => 2,
                _ => 1,
            };
            std::iter::repeat_n(points[index], copies)
        })
        .collect()
}
