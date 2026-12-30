use crate::Solid;
use crate::outline::{Corners, corner_normal, outward};
use crate::texture::{TextureFit, Uv, planar_uv};
use crate::trigonometry::sin_cos_degrees;
use crate::unroll::{Circle, unroll};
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
    /// The texture of every corner of the ring, from the seam and around to it.
    uvs: &'a [Uv],
}

/// A corner of a triangle.
#[derive(Clone, Copy)]
struct Corner {
    vertex: u32,
    normal: Vector,
    uv: Uv,
}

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

    /// The corner of a band where a side starts, or where it ends if `step` is 1.
    fn corner(&self, end: &BandEnd, circle: &Circle, side: usize, step: usize) -> Corner {
        let uv = end.uvs[circle.count_from_seam(side) + step];
        if end.ring.is_pole {
            return Corner {
                vertex: end.ring.first,
                normal: spread(end.normal, self.middles[side]),
                uv,
            };
        }
        let corner = (side + step) % self.corners.len();
        Corner {
            vertex: end.ring.first + corner as u32,
            normal: spread(end.normal, self.corners[corner]),
            uv,
        }
    }

    /// Where a direction falls, counting corners.
    fn corner_toward(&self, [x, y]: [f64; 2]) -> f64 {
        let segments = self.corners.len() as u32;
        let angle = libm::atan2(y, x).to_degrees() - side_angle(0.0, segments);
        angle * f64::from(segments) / 360.0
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
    fit: &TextureFit,
) -> Solid {
    let turn = Turn::new(segments);
    let circle = Circle::new(&turn.corners, turn.corner_toward(fit.seam), fit);
    let walls = unroll(profile, ends, corners, &circle, fit);
    let (positions, rings) = place_rings(profile, &turn);
    let mut triangles = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let mut facets = Vec::new();
    for (start, wall) in walls.into_iter().enumerate() {
        let end = (start + 1) % profile.len();
        let [below, above] = band_normals(profile, start, corners);
        let is_disk = wall.is_none();
        let [below_uvs, above_uvs] = wall.unwrap_or_else(|| {
            let facing = [0.0, 0.0, outward(profile, start)[1].signum()];
            [start, end].map(|point| {
                circle
                    .corners_from_seam()
                    .map(|corner| place(profile[point], turn.corners[corner]))
                    .map(|position| planar_uv(fit.stretched(position), facing))
                    .collect()
            })
        });
        let below = BandEnd {
            ring: &rings[start],
            normal: below,
            uvs: &below_uvs,
        };
        let above = BandEnd {
            ring: &rings[end],
            normal: above,
            uvs: &above_uvs,
        };
        for (side, triangle) in band(&below, &above, &turn, &circle) {
            triangles.push(triangle.map(|corner| corner.vertex));
            normals.push(triangle.map(|corner| corner.normal));
            uvs.push(triangle.map(|corner| corner.uv));
            facets.push(start as u32 * segments + if is_disk { 0 } else { side });
        }
    }
    if segments < ROUND_SEGMENTS {
        return Solid {
            uvs,
            ..Solid::flat(positions, triangles, facets)
        };
    }
    Solid {
        positions,
        triangles,
        normals,
        uvs,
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
        let corners = turn.corners.iter();
        positions.extend(corners.map(|direction| place([radius, height], *direction)));
    }
    (positions, rings)
}

fn place([radius, height]: ProfilePoint, (sin, cos): (f64, f64)) -> Vector {
    [radius * cos, radius * sin, height]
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
fn band(below: &BandEnd, above: &BandEnd, turn: &Turn, circle: &Circle) -> Vec<(u32, [Corner; 3])> {
    let count = turn.corners.len();
    (0..count)
        .flat_map(|side| {
            let [a, b] = [0, 1].map(|step| turn.corner(below, circle, side, step));
            let [c, d] = [1, 0].map(|step| turn.corner(above, circle, side, step));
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
