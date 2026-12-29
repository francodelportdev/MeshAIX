use crate::Solid;
use crate::trigonometry::sin_cos_degrees;

/// From this many sides a shape reads as round, and its corners sit on the axes.
const ROUND_SEGMENTS: u32 = 16;

/// A point of a profile: distance to the Z axis and height.
pub type ProfilePoint = [f64; 2];

/// Whether the last point of a profile joins the first one.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ProfileEnds {
    OnAxis,
    Joined,
}

struct Ring {
    first: u32,
    is_pole: bool,
}

/// Turns a profile around the Z axis.
///
/// The profile runs counterclockwise with the distance to the right and the height up.
pub fn lathe(profile: &[ProfilePoint], ends: ProfileEnds, segments: u32) -> Solid {
    let directions: Vec<(f64, f64)> = (0..segments)
        .map(|side| sin_cos_degrees(side_angle(side, segments)))
        .collect();
    let mut positions = Vec::new();
    let mut rings = Vec::new();
    for &[radius, height] in profile {
        let is_pole = radius == 0.0;
        rings.push(Ring {
            first: positions.len() as u32,
            is_pole,
        });
        if is_pole {
            positions.push([0.0, 0.0, height]);
            continue;
        }
        positions.extend(
            directions
                .iter()
                .map(|(sin, cos)| [radius * cos, radius * sin, height]),
        );
    }

    let mut triangles: Vec<[u32; 3]> = rings
        .windows(2)
        .flat_map(|pair| band(&pair[0], &pair[1], segments))
        .collect();
    if let (ProfileEnds::Joined, Some(last), Some(first)) = (ends, rings.last(), rings.first()) {
        triangles.extend(band(last, first, segments));
    }
    Solid {
        positions,
        triangles,
    }
}

/// Points a flat side to the front in prisms, and a corner to each axis in round shapes.
fn side_angle(side: u32, segments: u32) -> f64 {
    let turn = 360.0 * f64::from(side) / f64::from(segments);
    if segments >= ROUND_SEGMENTS {
        return turn;
    }
    turn - 90.0 + 180.0 / f64::from(segments)
}

fn band(below: &Ring, above: &Ring, segments: u32) -> Vec<[u32; 3]> {
    (0..segments)
        .flat_map(|side| {
            let next = (side + 1) % segments;
            let [a, b] = [below.first + side, below.first + next];
            let [c, d] = [above.first + next, above.first + side];
            match (below.is_pole, above.is_pole) {
                (true, true) => vec![],
                (true, false) => vec![[below.first, c, d]],
                (false, true) => vec![[a, b, above.first]],
                (false, false) => vec![[a, b, c], [a, c, d]],
            }
        })
        .collect()
}
