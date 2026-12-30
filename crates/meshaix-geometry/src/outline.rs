use crate::vector::normalize;

/// Cosine of 23.25 degrees, between the turns of a circle with 16 sides and one with 15.
const MIN_SMOOTH_COSINE: f64 = 0.918_8;

/// How light behaves where two sides of an outline meet.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Corners {
    Smooth,
    Sharp,
    /// Smooth where the outline turns as little as a circle with 16 or more sides.
    ByAngle,
}

/// Points out of a side of a counterclockwise outline, and is as long as the side.
pub fn outward(points: &[[f64; 2]], side: usize) -> [f64; 2] {
    let [start, end] = [points[side], points[(side + 1) % points.len()]];
    [end[1] - start[1], start[0] - end[0]]
}

/// Whether an outline has no sharp edge between a side and the next one.
pub fn joins_smoothly(points: &[[f64; 2]], side: usize, corners: Corners) -> bool {
    let next = outward(points, (side + 1) % points.len());
    is_smooth(outward(points, side), next, corners)
}

fn is_smooth(side: [f64; 2], neighbor: [f64; 2], corners: Corners) -> bool {
    let [a, b] = [normalize(side), normalize(neighbor)];
    match corners {
        Corners::Smooth => true,
        Corners::Sharp => false,
        Corners::ByAngle => a[0] * b[0] + a[1] * b[1] >= MIN_SMOOTH_COSINE,
    }
}

/// The direction a side faces at the corner it shares with its neighbor.
pub fn corner_normal(side: [f64; 2], neighbor: [f64; 2], corners: Corners) -> [f64; 2] {
    if !is_smooth(side, neighbor, corners) {
        return normalize(side);
    }
    // Longer sides weigh more, so a flat side next to a small curve still looks flat.
    normalize([side[0] + neighbor[0], side[1] + neighbor[1]])
}
