use std::f64::consts::PI;

use crate::vector::{Vector, cross, dot, subtract};
use crate::{Bounds, Solid};

const LEAF_TRIANGLES: usize = 4;
/// How many steps of a search happen between two looks at the clock.
const STEPS_BETWEEN_CHECKS: usize = 1024;

type Triangle = [Vector; 3];

/// The shortest way between two surfaces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gap {
    /// Meters. 0 if the surfaces touch or cross.
    pub distance: f64,
    pub from: [f64; 3],
    pub to: [f64; 3],
}

/// The triangles of a surface, grouped by closeness to measure distances quickly.
#[derive(Debug)]
pub struct SurfaceTree {
    /// A group comes right before its first half.
    nodes: Vec<Node>,
    triangles: Vec<Triangle>,
}

/// The search was asked to stop before it had an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchStopped;

/// Two groups that may hold the closest triangles.
struct Candidate {
    /// Squared distances.
    closest_possible: f64,
    between_centers: f64,
    a: usize,
    b: usize,
}

#[derive(Debug)]
struct Node {
    bounds: Bounds,
    content: Content,
}

#[derive(Clone, Copy, Debug)]
enum Content {
    Triangles { start: usize, end: usize },
    Halves { second: usize },
}

impl SurfaceTree {
    /// Groups the triangles of a solid, with every point moved by `place`.
    pub fn new(solid: &Solid, place: impl Fn([f64; 3]) -> [f64; 3]) -> Self {
        let points: Vec<Vector> = solid.positions.iter().copied().map(place).collect();
        let mut tree = Self {
            nodes: Vec::new(),
            triangles: solid
                .triangles
                .iter()
                .map(|triangle| triangle.map(|index| points[index as usize]))
                .collect(),
        };
        if !tree.triangles.is_empty() {
            tree.add_group(0, solid.triangles.len());
        }
        tree
    }

    fn add_group(&mut self, start: usize, end: usize) {
        let group = &mut self.triangles[start..end];
        let bounds = Bounds::around(group.iter().flatten().copied());
        let index = self.nodes.len();
        if group.len() <= LEAF_TRIANGLES {
            let content = Content::Triangles { start, end };
            self.nodes.push(Node { bounds, content });
            return;
        }
        let size = subtract(bounds.max, bounds.min);
        let longest = (0..3).fold(
            0,
            |best, axis| if size[axis] > size[best] { axis } else { best },
        );
        let place = |triangle: &Triangle| triangle.iter().map(|point| point[longest]).sum::<f64>();
        let half = group.len() / 2;
        group.select_nth_unstable_by(half, |a, b| place(a).total_cmp(&place(b)));
        self.nodes.push(Node {
            bounds,
            content: Content::Halves { second: 0 },
        });
        self.add_group(start, start + half);
        let second = self.nodes.len();
        self.nodes[index].content = Content::Halves { second };
        self.add_group(start + half, end);
    }

    /// Finds the shortest way to another surface, or nothing if one of them is empty.
    pub fn gap_to(
        &self,
        other: &Self,
        should_stop: &dyn Fn() -> bool,
    ) -> Result<Option<Gap>, SearchStopped> {
        self.search(other, f64::INFINITY, should_stop)
    }

    /// Whether another surface is at most this far, which is faster than measuring the distance.
    pub fn is_within(
        &self,
        other: &Self,
        distance: f64,
        should_stop: &dyn Fn() -> bool,
    ) -> Result<bool, SearchStopped> {
        let found = self.search(other, distance, should_stop)?;
        Ok(found.is_some())
    }

    /// Finds the shortest way. With a finite `range`, any way that is not longer will do.
    fn search(
        &self,
        other: &Self,
        range: f64,
        should_stop: &dyn Fn() -> bool,
    ) -> Result<Option<Gap>, SearchStopped> {
        if self.nodes.is_empty() || other.nodes.is_empty() {
            return Ok(None);
        }
        let candidate = |a: usize, b: usize| {
            let [own, others] = [&self.nodes[a].bounds, &other.nodes[b].bounds];
            Candidate {
                closest_possible: squared_distance_between(own, others),
                between_centers: squared_center_distance(own, others),
                a,
                b,
            }
        };
        let enough = if range.is_finite() {
            range * range
        } else {
            0.0
        };
        let mut best: Option<(f64, Vector, Vector)> = None;
        let mut waiting = vec![candidate(0, 0)];
        let mut steps = 0;
        while let Some(Candidate {
            closest_possible,
            a,
            b,
            ..
        }) = waiting.pop()
        {
            steps += 1;
            if steps % STEPS_BETWEEN_CHECKS == 0 && should_stop() {
                return Err(SearchStopped);
            }
            if closest_possible > range * range
                || best.is_some_and(|(squared, ..)| closest_possible >= squared)
            {
                continue;
            }
            let pairs = match (self.nodes[a].content, other.nodes[b].content) {
                (
                    Content::Triangles { start, end },
                    Content::Triangles {
                        start: other_start,
                        end: other_end,
                    },
                ) => {
                    for first in &self.triangles[start..end] {
                        for second in &other.triangles[other_start..other_end] {
                            let found = triangle_gap(first, second);
                            if best.is_none_or(|(squared, ..)| found.0 < squared) {
                                best = Some(found);
                            }
                        }
                    }
                    if best.is_some_and(|(squared, ..)| squared <= enough) {
                        break;
                    }
                    continue;
                }
                (Content::Halves { second }, Content::Triangles { .. }) => {
                    [(a + 1, b), (second, b)]
                }
                (Content::Triangles { .. }, Content::Halves { second }) => {
                    [(a, b + 1), (a, second)]
                }
                (Content::Halves { second: own }, Content::Halves { second }) => {
                    if diagonal(&self.nodes[a].bounds) > diagonal(&other.nodes[b].bounds) {
                        [(a + 1, b), (own, b)]
                    } else {
                        [(a, b + 1), (a, second)]
                    }
                }
            };
            let mut pairs = pairs.map(|(a, b)| candidate(a, b));
            // The last one goes first, and a short distance soon rules out the rest.
            pairs.sort_by(|first, second| {
                second
                    .closest_possible
                    .total_cmp(&first.closest_possible)
                    .then(second.between_centers.total_cmp(&first.between_centers))
            });
            waiting.extend(pairs);
        }
        let found = best.filter(|(squared, ..)| *squared <= range * range);
        Ok(found.map(|(squared, from, to)| Gap {
            distance: squared.sqrt(),
            from,
            to,
        }))
    }

    /// Whether a point is inside the surface, which must be closed.
    pub fn contains(&self, point: [f64; 3]) -> bool {
        let angle: f64 = self
            .triangles
            .iter()
            .map(|triangle| seen_angle(triangle.map(|corner| subtract(corner, point))))
            .sum();
        // The whole surface covers 4 pi seen from inside, and nothing seen from outside.
        angle > 2.0 * PI
    }
}

/// How much of the view a triangle covers from the origin, negative if seen from behind.
fn seen_angle([a, b, c]: Triangle) -> f64 {
    let [la, lb, lc] = [a, b, c].map(|corner| dot(corner, corner).sqrt());
    let below = la * lb * lc + dot(a, b) * lc + dot(b, c) * la + dot(c, a) * lb;
    2.0 * libm::atan2(dot(a, cross(b, c)), below)
}

fn squared_distance_between(a: &Bounds, b: &Bounds) -> f64 {
    (0..3)
        .map(|axis| {
            let gap = (a.min[axis] - b.max[axis]).max(b.min[axis] - a.max[axis]);
            gap.max(0.0) * gap.max(0.0)
        })
        .sum()
}

/// Four times the squared distance, which is enough to compare.
fn squared_center_distance(a: &Bounds, b: &Bounds) -> f64 {
    (0..3)
        .map(|axis| {
            let way = a.min[axis] + a.max[axis] - b.min[axis] - b.max[axis];
            way * way
        })
        .sum()
}

fn diagonal(bounds: &Bounds) -> f64 {
    let size = subtract(bounds.max, bounds.min);
    dot(size, size)
}

/// The squared distance between two triangles, and the closest point of each.
fn triangle_gap(first: &Triangle, second: &Triangle) -> (f64, Vector, Vector) {
    let edges = |[a, b, c]: &Triangle| [(*a, *b), (*b, *c), (*c, *a)];
    let crossings = edges(first)
        .into_iter()
        .filter_map(|edge| crossing(edge, second))
        .chain(
            edges(second)
                .into_iter()
                .filter_map(|edge| crossing(edge, first)),
        );
    if let Some(point) = crossings.into_iter().next() {
        return (0.0, point, point);
    }
    let from_first = first.map(|point| (point, closest_on_triangle(point, second)));
    let from_second = second.map(|point| (closest_on_triangle(point, first), point));
    let between_edges = edges(first)
        .into_iter()
        .flat_map(|edge| edges(second).map(|other| closest_on_segments(edge, other)));
    from_first
        .into_iter()
        .chain(from_second)
        .chain(between_edges)
        .map(|(from, to)| {
            let way = subtract(to, from);
            (dot(way, way), from, to)
        })
        .fold((f64::INFINITY, first[0], second[0]), |best, found| {
            if found.0 < best.0 { found } else { best }
        })
}

fn along(start: Vector, direction: Vector, amount: f64) -> Vector {
    std::array::from_fn(|axis| start[axis] + direction[axis] * amount)
}

/// Where a segment goes through a triangle.
fn crossing((start, end): (Vector, Vector), [a, b, c]: &Triangle) -> Option<Vector> {
    let normal = cross(subtract(*b, *a), subtract(*c, *a));
    let [before, after] = [start, end].map(|point| dot(subtract(point, *a), normal));
    // Triangles on the same plane touch at their edges, which are measured apart.
    if before * after > 0.0 || before == after {
        return None;
    }
    let point = along(start, subtract(end, start), before / (before - after));
    [(a, b), (b, c), (c, a)]
        .into_iter()
        .all(|(from, to)| dot(cross(subtract(*to, *from), subtract(point, *from)), normal) >= 0.0)
        .then_some(point)
}

fn closest_on_triangle(point: Vector, [a, b, c]: &Triangle) -> Vector {
    let normal = cross(subtract(*b, *a), subtract(*c, *a));
    let size = dot(normal, normal);
    let is_over = [(a, b), (b, c), (c, a)]
        .into_iter()
        .all(|(from, to)| dot(cross(subtract(*to, *from), subtract(point, *from)), normal) >= 0.0);
    if is_over && size > 0.0 {
        return along(point, normal, dot(subtract(*a, point), normal) / size);
    }
    let distance = |other: &Vector| {
        let way = subtract(*other, point);
        dot(way, way)
    };
    let [first, second, third] =
        [(a, b), (b, c), (c, a)].map(|(from, to)| closest_on_segment(point, *from, *to));
    [second, third].into_iter().fold(first, |best, other| {
        if distance(&other) < distance(&best) {
            other
        } else {
            best
        }
    })
}

fn closest_on_segment(point: Vector, start: Vector, end: Vector) -> Vector {
    let direction = subtract(end, start);
    let length = dot(direction, direction);
    if length == 0.0 {
        return start;
    }
    let amount = dot(subtract(point, start), direction) / length;
    along(start, direction, amount.clamp(0.0, 1.0))
}

/// The closest points of two segments, unless an end is closer, which is measured apart.
fn closest_on_segments(first: (Vector, Vector), second: (Vector, Vector)) -> (Vector, Vector) {
    let [u, v] = [first, second].map(|(start, end)| subtract(end, start));
    let start = subtract(first.0, second.0);
    let [uu, uv, vv] = [dot(u, u), dot(u, v), dot(v, v)];
    let crossed = uu * vv - uv * uv;
    let amount = if crossed > 0.0 {
        ((uv * dot(v, start) - vv * dot(u, start)) / crossed).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let on_second = closest_on_segment(along(first.0, u, amount), second.0, second.1);
    (closest_on_segment(on_second, first.0, first.1), on_second)
}
