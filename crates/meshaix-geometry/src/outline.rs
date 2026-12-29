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

/// The direction a side faces at the corner it shares with its neighbor.
pub fn corner_normal(side: [f64; 2], neighbor: [f64; 2], corners: Corners) -> [f64; 2] {
    let [a, b] = [normalize(side), normalize(neighbor)];
    let is_smooth = match corners {
        Corners::Smooth => true,
        Corners::Sharp => false,
        Corners::ByAngle => a[0] * b[0] + a[1] * b[1] >= MIN_SMOOTH_COSINE,
    };
    if !is_smooth {
        return a;
    }
    // Longer sides weigh more, so a flat side next to a small curve still looks flat.
    normalize([side[0] + neighbor[0], side[1] + neighbor[1]])
}
