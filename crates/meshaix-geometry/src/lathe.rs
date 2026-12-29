use crate::Solid;
use crate::outline::{Corners, corner_normal, outward};
use crate::trigonometry::sin_cos_degrees;
use crate::vector::Vector;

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

/// The circle that a profile point draws around the axis.
struct Ring {
    first: u32,
    is_pole: bool,
}

/// One end of a band: its ring and the direction of the profile there.
struct BandEnd<'a> {
    ring: &'a Ring,
    normal: [f64; 2],
}

/// A corner of a triangle: its vertex and the direction the surface faces.
type Corner = (u32, Vector);

/// Sine and cosine of the corners of the circle, and of the middle of its sides.
struct Turn {
    corners: Vec<(f64, f64)>,
    middles: Vec<(f64, f64)>,
}

impl Turn {
    fn new(segments: u32) -> Self {
        let directions = |offset: f64| {
            (0..segments)
                .map(|side| sin_cos_degrees(side_angle(f64::from(side) + offset, segments)))
                .collect()
        };
        Self {
            corners: directions(0.0),
            middles: directions(0.5),
        }
    }

    /// The corner of a band at one end of a side.
    fn corner(&self, end: &BandEnd, side: usize, corner: usize) -> Corner {
        if end.ring.is_pole {
            return (end.ring.first, spread(end.normal, self.middles[side]));
        }
        let vertex = end.ring.first + corner as u32;
        (vertex, spread(end.normal, self.corners[corner]))
    }
}

/// Turns a profile around the Z axis.
///
/// The profile runs counterclockwise with the distance to the right and the height up.
pub fn lathe(
    profile: &[ProfilePoint],
    ends: ProfileEnds,
    corners: Corners,
    segments: u32,
) -> Solid {
    let turn = Turn::new(segments);
    let (positions, rings) = place_rings(profile, &turn);
    let bands = match ends {
        ProfileEnds::OnAxis => profile.len() - 1,
        ProfileEnds::Joined => profile.len(),
    };
    let mut triangles = Vec::new();
    let mut normals = Vec::new();
    let mut facets = Vec::new();
    for start in 0..bands {
        let end = (start + 1) % profile.len();
        let [below, above] = band_normals(profile, start, corners);
        let below = BandEnd {
            ring: &rings[start],
            normal: below,
        };
        let above = BandEnd {
            ring: &rings[end],
            normal: above,
        };
        let is_disk = profile[start][1] == profile[end][1];
        for (side, triangle) in band(&below, &above, &turn) {
            triangles.push(triangle.map(|(vertex, _)| vertex));
            normals.push(triangle.map(|(_, normal)| normal));
            facets.push(start as u32 * segments + if is_disk { 0 } else { side });
        }
    }
    if segments < ROUND_SEGMENTS {
        return Solid::flat(positions, triangles, facets);
    }
    Solid {
        positions,
        triangles,
        normals,
        facets,
    }
}

fn place_rings(profile: &[ProfilePoint], turn: &Turn) -> (Vec<Vector>, Vec<Ring>) {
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
        let place = |(sin, cos): &(f64, f64)| [radius * cos, radius * sin, height];
        positions.extend(turn.corners.iter().map(place));
    }
    (positions, rings)
}

/// Points a flat side to the front in prisms, and a corner to each axis in round shapes.
fn side_angle(side: f64, segments: u32) -> f64 {
    let turn = 360.0 * side / f64::from(segments);
    if segments >= ROUND_SEGMENTS {
        return turn;
    }
    turn - 90.0 + 180.0 / f64::from(segments)
}

/// The direction of the profile at both ends of a band.
fn band_normals(profile: &[ProfilePoint], start: usize, corners: Corners) -> [[f64; 2]; 2] {
    let count = profile.len();
    let end = (start + 1) % count;
    let own = outward(profile, start);
    let at = |point: usize, neighbor: usize| {
        // At the axis, the surface continues on the opposite side of the turn.
        let neighbor = if profile[point][0] == 0.0 {
            [-own[0], own[1]]
        } else {
            outward(profile, neighbor)
        };
        corner_normal(own, neighbor, corners)
    };
    [at(start, (start + count - 1) % count), at(end, end)]
}

fn spread([away, up]: [f64; 2], (sin, cos): (f64, f64)) -> Vector {
    [away * cos, away * sin, up]
}

/// The triangles between two rings, each with the number of its side.
fn band(below: &BandEnd, above: &BandEnd, turn: &Turn) -> Vec<(u32, [Corner; 3])> {
    let count = turn.corners.len();
    (0..count)
        .flat_map(|side| {
            let next = (side + 1) % count;
            let [a, b] = [side, next].map(|corner| turn.corner(below, side, corner));
            let [c, d] = [next, side].map(|corner| turn.corner(above, side, corner));
            let triangles = match (below.ring.is_pole, above.ring.is_pole) {
                (true, true) => vec![],
                (true, false) => vec![[a, c, d]],
                (false, true) => vec![[a, b, c]],
                (false, false) => vec![[a, b, c], [a, c, d]],
            };
            triangles
                .into_iter()
                .map(move |triangle| (side as u32, triangle))
        })
        .collect()
}
