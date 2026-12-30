use std::f64::consts::PI;

use crate::lathe::{ProfileEnds, ProfilePoint};
use crate::outline::{Corners, joins_smoothly};
use crate::texture::{TextureFit, Uv};

/// Ignores rounding when a cone is almost flat, and its rings almost reach their apex.
const ROUNDING: f64 = 1e-9;

/// The corners of a circle, starting at the seam.
pub struct Circle {
    /// The corner where the texture starts and ends.
    seam: usize,
    /// Where the front is, counting sides from the seam.
    front: f64,
    /// The length of each side, from the seam, for a radius of 1.
    sides: Vec<f64>,
    /// How much longer the radius gets when stretched. An average for ellipses.
    radius_stretch: f64,
}

impl Circle {
    /// Measures a circle with corners given as sine and cosine.
    ///
    /// `seam` is the position of the seam, counting corners.
    pub fn new(corners: &[(f64, f64)], seam: f64, fit: &TextureFit) -> Self {
        let count = corners.len();
        // The margin decides ties, which rounding would break at random.
        let first = (seam - ROUNDING).round();
        let seam_corner = first.rem_euclid(count as f64) as usize;
        let length = |side: usize, [x, y]: [f64; 2]| {
            let [(sin, cos), (next_sin, next_cos)] =
                [side, side + 1].map(|corner| corners[(seam_corner + corner) % count]);
            libm::hypot((next_cos - cos) * x, (next_sin - sin) * y)
        };
        let [x, y, _] = fit.stretch;
        let total = |stretch: [f64; 2]| (0..count).map(|side| length(side, stretch)).sum::<f64>();
        let radius_stretch = total([x, y]) / total([1.0; 2]);
        Self {
            seam: seam_corner,
            front: seam - first + count as f64 / 2.0,
            sides: (0..count)
                .map(|side| length(side, [x, y]) / radius_stretch)
                .collect(),
            radius_stretch,
        }
    }

    /// Counts a side from the seam instead of from the first corner.
    pub fn count_from_seam(&self, side: usize) -> usize {
        (side + self.sides.len() - self.seam) % self.sides.len()
    }

    /// Every corner from the seam and around to it, counted from the first one.
    pub fn corners_from_seam(&self) -> impl Iterator<Item = usize> {
        let count = self.sides.len();
        (0..=count).map(move |corner| (self.seam + corner) % count)
    }

    /// Adds up a value for each side, with zero at the front.
    fn add_up(&self, value: impl Fn(f64) -> f64) -> Vec<f64> {
        let mut sums = vec![0.0];
        let mut sum = 0.0;
        for side in &self.sides {
            sum += value(*side);
            sums.push(sum);
        }
        let before = self.front.floor() as usize;
        let start = sums[before];
        let next = sums.get(before + 1).copied().unwrap_or(start);
        let front = start + (next - start) * self.front.fract();
        sums.iter().map(|sum| sum - front).collect()
    }
}

/// The texture at both ends of a band, for every corner from the seam and around to it.
pub type BandUvs = [Vec<Uv>; 2];

/// A ring of the stretched shape: its radius and its distance along the profile.
#[derive(Clone, Copy)]
struct Ring {
    radius: f64,
    along: f64,
}

/// A way to lay the wall between some rings on the texture. Heights along the profile are exact.
#[derive(Clone, Copy)]
enum Unrolling {
    /// Every ring is as long as one of this radius, like the label of a can.
    Strip { radius: f64 },
    /// Every ring is straight and keeps its length.
    Straight,
    /// Every ring is an arc and keeps its length, like a paper cone laid open.
    Fan { apex: f64 },
}

impl Unrolling {
    /// How much the texture stretches at the worst point, as a logarithm. 0 is exact.
    fn distortion(self, rings: &[Ring]) -> f64 {
        if let Self::Strip { radius } = self {
            return rings
                .iter()
                .map(|ring| libm::log(ring.radius / radius).abs())
                .fold(0.0, f64::max);
        }
        rings
            .windows(2)
            .map(|pair| self.slant(pair[0], pair[1]))
            .fold(0.0, f64::max)
    }

    /// How much a band leans at the seam, where it is worst, turned into a stretch.
    fn slant(self, below: Ring, above: Ring) -> f64 {
        let slope = (above.radius - below.radius) / (above.along - below.along);
        let bend = match self {
            Self::Fan { apex } => {
                let [low, high] = [below, above].map(|ring| ring.along - apex);
                let fits = |ring: Ring| (ring.along - apex).abs() >= ring.radius * (1.0 - ROUNDING);
                if !fits(below) || !fits(above) || low * high < -ROUNDING {
                    return f64::INFINITY;
                }
                (below.radius + above.radius) / (low + high)
            }
            Self::Strip { .. } | Self::Straight => 0.0,
        };
        libm::asinh((slope - bend).abs() * PI / 2.0)
    }

    fn ring_uvs(self, ring: Ring, circle: &Circle) -> Vec<Uv> {
        let straight = |radius: f64| {
            circle
                .add_up(|side| side * radius)
                .into_iter()
                .map(|u| [u, ring.along])
                .collect()
        };
        match self {
            Self::Strip { radius } => straight(radius),
            Self::Fan { apex } if ring.radius > 0.0 => {
                let reach = ring.along - apex;
                let turn = |side: f64| {
                    2.0 * libm::asin((side * ring.radius / (2.0 * reach)).clamp(-1.0, 1.0))
                };
                circle
                    .add_up(turn)
                    .into_iter()
                    .map(|angle| {
                        let (sin, cos) = libm::sincos(angle);
                        [reach * sin, apex + reach * cos]
                    })
                    .collect()
            }
            Self::Straight | Self::Fan { .. } => straight(ring.radius),
        }
    }
}

/// Chooses the unrolling that distorts the texture the least.
///
/// It is exact on cylinders and cones. No unrolling is exact on a surface curved both ways.
fn choose_unrolling(rings: &[Ring]) -> Unrolling {
    let radii = || rings.iter().map(|ring| ring.radius);
    let [narrowest, widest] = [
        radii().fold(f64::INFINITY, f64::min),
        radii().fold(0.0, f64::max),
    ];
    let strip = (narrowest > 0.0).then(|| Unrolling::Strip {
        radius: (narrowest * widest).sqrt(),
    });
    let fans = rings.windows(2).filter_map(|pair| {
        let slope = (pair[1].radius - pair[0].radius) / (pair[1].along - pair[0].along);
        (slope.abs() > ROUNDING).then(|| Unrolling::Fan {
            apex: pair[0].along - pair[0].radius / slope,
        })
    });
    strip
        .into_iter()
        .chain([Unrolling::Straight])
        .chain(fans)
        .map(|unrolling| (unrolling, unrolling.distortion(rings)))
        .min_by(|(_, a), (_, b)| a.total_cmp(b))
        .map_or(Unrolling::Straight, |(unrolling, _)| unrolling)
}

/// Lays the walls of a turned profile on the texture. Flat rings and disks get nothing.
///
/// The texture only breaks at the seam and at sharp edges, where it still matches at the front.
pub fn unroll(
    profile: &[ProfilePoint],
    ends: ProfileEnds,
    corners: Corners,
    circle: &Circle,
    fit: &TextureFit,
) -> Vec<Option<BandUvs>> {
    let count = profile.len();
    let bands = match ends {
        ProfileEnds::OnAxis => count - 1,
        ProfileEnds::Joined => count,
    };
    let is_wall = |band: usize| profile[band][1] != profile[(band + 1) % count][1];
    let continues = |band: usize| {
        let previous = (band + count - 1) % count;
        (band > 0 || ends == ProfileEnds::Joined)
            && profile[band][0] > 0.0
            && is_wall(previous)
            && is_wall(band)
            && joins_smoothly(profile, previous, corners)
    };
    let narrowest = || (0..bands).min_by(|a, b| profile[*a][0].total_cmp(&profile[*b][0]));
    // A ring without edges, such as a torus, is cut on the inside.
    let first = (0..bands)
        .find(|band| !continues(*band))
        .or_else(narrowest)
        .unwrap_or(0);

    let ring_at = |point: usize, along: f64| Ring {
        radius: profile[point % count][0] * circle.radius_stretch,
        along,
    };
    let mut uvs = vec![None; bands];
    let mut along = profile[first][1] * fit.stretch[2];
    let mut start = 0;
    while start < bands {
        let band_at = |step: usize| (first + step) % bands;
        if !is_wall(band_at(start)) {
            start += 1;
            continue;
        }
        let length = 1
            + (start + 1..bands)
                .take_while(|step| continues(band_at(*step)))
                .count();
        let mut rings = vec![ring_at(band_at(start), along)];
        // Walls that go down would read upside down.
        let mut upward = 0.0;
        for step in start..start + length {
            let [from, to] = [band_at(step), band_at(step) + 1].map(|point| profile[point % count]);
            let rise = (to[1] - from[1]) * fit.stretch[2];
            let away = (to[0] - from[0]) * circle.radius_stretch;
            along += libm::hypot(away, rise);
            upward += rise * (from[0] + to[0]);
            rings.push(ring_at(band_at(step) + 1, along));
        }
        let sign = if upward < 0.0 { -1.0 } else { 1.0 };
        let unrolling = choose_unrolling(&rings);
        let ring_uvs: Vec<Vec<Uv>> = rings
            .iter()
            .map(|ring| {
                let uvs = unrolling.ring_uvs(*ring, circle).into_iter();
                uvs.map(|uv| uv.map(|value| value * sign)).collect()
            })
            .collect();
        for (step, pair) in ring_uvs.windows(2).enumerate() {
            uvs[band_at(start + step)] = Some([pair[0].clone(), pair[1].clone()]);
        }
        start += length;
    }
    uvs
}
