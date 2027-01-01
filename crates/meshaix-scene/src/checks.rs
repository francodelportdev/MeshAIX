use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use meshaix_geometry::{
    BooleanBackend, BooleanError, Bounds, Cancellation, Gap, ManifoldBackend, SearchStopped, Solid,
};
use serde::Serialize;

use crate::Part;
use crate::layout::Groups;
use crate::pose::{Point, subtract};
use crate::suggestion::{Move, describe_move, describe_way, suggest};

/// Checks must not delay a change that is already valid.
const MAX_TIME: Duration = Duration::from_secs(1);
/// A smaller gap cannot be seen, and round shapes with flat sides leave gaps like this, in meters.
const MAX_CONTACT_GAP: f64 = 0.001;
/// In small models the gap must be small next to the model too.
const CONTACT_SHARE: f64 = 0.01;
const MIN_CONTACT_GAP: f64 = 0.000_001;
/// Parts often sink into others, like a blade in its handle, but some of it still shows.
const MIN_HIDDEN_SHARE: f64 = 0.9;
/// More would fill the context of an agent, which fixes a few at a time anyway.
const MAX_WARNINGS: usize = 10;

/// Something in the model that is probably a mistake, but does not block a change.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Warning {
    #[serde(rename = "type")]
    pub kind: WarningKind,
    pub part_ids: Vec<String>,
    /// What happens and how to fix it, written for an agent.
    pub message: String,
}

/// The type of a warning.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WarningKind {
    /// Some parts do not touch the rest of the model.
    Floating,
    /// A part is almost completely inside another one.
    Overlap,
    /// The checks could not finish, so there may be other problems.
    Incomplete,
}

/// Keeps the first warnings and tells how many were left out.
///
/// The parts in `changed` go first, in the order of their groups.
pub fn limit_warnings(mut warnings: Vec<Warning>, changed: [&[&str]; 2]) -> (Vec<Warning>, usize) {
    warnings.sort_by_key(|warning| {
        // Without this one, a short list would look like a model with nothing else wrong.
        if warning.kind == WarningKind::Incomplete {
            return 0;
        }
        let names_any = |group: &[&str]| warning.part_ids.iter().any(|id| group.contains(&&**id));
        1 + changed
            .iter()
            .position(|group| names_any(group))
            .unwrap_or(changed.len())
    });
    let left_out = warnings.len().saturating_sub(MAX_WARNINGS);
    warnings.truncate(MAX_WARNINGS);
    (warnings, left_out)
}

/// Looks for parts that float or are hidden inside others, in the whole model.
pub fn check_parts(parts: &[Part], cancellation: &Cancellation) -> Vec<Warning> {
    check_parts_within(parts, cancellation, MAX_TIME)
}

fn check_parts_within(parts: &[Part], cancellation: &Cancellation, time: Duration) -> Vec<Warning> {
    if parts.len() < 2 {
        return Vec::new();
    }
    let checker = Checker::new(parts, cancellation, time);
    let mut warnings = Vec::new();
    let result = checker
        .find_floating(&mut warnings)
        .and_then(|()| checker.find_hidden(&mut warnings));
    if let Err(reason) = result {
        warnings.push(Warning {
            kind: WarningKind::Incomplete,
            part_ids: Vec::new(),
            message: format!(
                "The change was applied, but not every part was checked: {reason}. \
                 Some parts may float or be hidden inside others."
            ),
        });
    }
    warnings
}

struct Checker<'a> {
    parts: &'a [Part],
    groups: Groups,
    bounds: Vec<Bounds>,
    contact_gap: f64,
    cancellation: &'a Cancellation,
    start: Instant,
    time: Duration,
}

/// The shortest way from a part to another one.
struct Nearest {
    part: usize,
    other: usize,
    gap: Gap,
}

impl<'a> Checker<'a> {
    fn new(parts: &'a [Part], cancellation: &'a Cancellation, time: Duration) -> Self {
        let bounds: Vec<Bounds> = parts.iter().map(Part::bounds).collect();
        let model = join_bounds(&bounds);
        let largest = subtract(model.max, model.min)
            .into_iter()
            .fold(0.0, f64::max);
        Self {
            parts,
            groups: Groups::of(parts),
            bounds,
            contact_gap: (largest * CONTACT_SHARE).clamp(MIN_CONTACT_GAP, MAX_CONTACT_GAP),
            cancellation,
            start: Instant::now(),
            time,
        }
    }

    fn is_stopped(&self) -> bool {
        self.start.elapsed() >= self.time || self.cancellation.is_cancelled()
    }

    fn stop_reason(&self) -> String {
        format!("it took more than {} s", self.time.as_secs_f64())
    }

    fn check_time(&self) -> Result<(), String> {
        if self.is_stopped() {
            return Err(self.stop_reason());
        }
        Ok(())
    }

    fn volume(&self, part: usize) -> f64 {
        let part = &self.parts[part];
        part.solid.volume() * part.frame.scale.powi(3)
    }

    fn gap(&self, part: usize, other: usize) -> Result<Gap, String> {
        self.check_time()?;
        self.parts[part]
            .surface()
            .gap_to(self.parts[other].surface(), &|| self.is_stopped())
            .map_err(|SearchStopped| self.stop_reason())?
            .ok_or_else(|| "a part has no surface".to_owned())
    }

    fn touch(&self, part: usize, other: usize) -> Result<bool, String> {
        self.check_time()?;
        let is_near = self.parts[part]
            .surface()
            .is_within(self.parts[other].surface(), self.contact_gap, &|| {
                self.is_stopped()
            })
            .map_err(|SearchStopped| self.stop_reason())?;
        if is_near {
            return Ok(true);
        }
        // Their surfaces do not meet, so one is completely inside the other or outside.
        let holds = |outer: usize, inner: usize| {
            is_box_inside(&self.bounds[inner], &self.bounds[outer])
                && self.parts[inner]
                    .model_points()
                    .next()
                    .is_some_and(|point| self.parts[outer].surface().contains(point))
        };
        Ok(holds(part, other) || holds(other, part))
    }

    /// Numbers the parts so the ones that touch, directly or through others, share a number.
    fn find_clusters(&self) -> Result<Vec<usize>, String> {
        let mut clusters: Vec<usize> = (0..self.parts.len()).collect();
        for part in 0..self.parts.len() {
            for other in part + 1..self.parts.len() {
                let is_near =
                    box_distance(&self.bounds[part], &self.bounds[other]) <= self.contact_gap;
                let [own, joined] = [clusters[part], clusters[other]];
                if own == joined || !is_near || !self.touch(part, other)? {
                    continue;
                }
                for cluster in &mut clusters {
                    if *cluster == joined {
                        *cluster = own;
                    }
                }
            }
        }
        Ok(clusters)
    }

    fn find_floating(&self, warnings: &mut Vec<Warning>) -> Result<(), String> {
        let mut clusters: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (part, number) in self.find_clusters()?.into_iter().enumerate() {
            clusters.entry(number).or_default().push(part);
        }
        if clusters.len() < 2 {
            return Ok(());
        }
        let main = self.main_cluster(clusters.values());
        for cluster in clusters.into_values() {
            if cluster[0] == main {
                continue;
            }
            self.check_time()?;
            let warning = match self.broken_link(&cluster) {
                Some((part, base)) => {
                    let gap = self.gap(part, base)?;
                    let nearest = Nearest {
                        part,
                        other: base,
                        gap,
                    };
                    self.floating_warning(&cluster, &nearest, "It follows")
                }
                None => {
                    let nearest = self.nearest_outside(&cluster)?;
                    self.floating_warning(&cluster, &nearest, "The nearest is")
                }
            };
            warnings.push(warning);
        }
        Ok(())
    }

    /// Chooses which touching parts are the model, and gives the first one. The others float.
    fn main_cluster<'b>(&self, clusters: impl Iterator<Item = &'b Vec<usize>>) -> usize {
        let group_sizes = self.groups.sizes();
        // A lid that follows a chest floats over it, and not the chest under the lid.
        let weight = |cluster: &[usize]| {
            let followers = cluster.iter().map(|part| group_sizes[*part]);
            let volume: f64 = cluster.iter().map(|part| self.volume(*part)).sum();
            (followers.max().unwrap_or(0), cluster.len(), volume)
        };
        clusters
            .map(|cluster| (weight(cluster), cluster[0]))
            .reduce(|best, next| {
                let ((followers, count, volume), _) = &best;
                let ((next_followers, next_count, next_volume), _) = &next;
                let order = next_followers
                    .cmp(followers)
                    .then(next_count.cmp(count))
                    .then(next_volume.total_cmp(volume));
                if order.is_gt() { next } else { best }
            })
            .map_or(0, |(_, first)| first)
    }

    /// Finds a part that follows one outside its cluster, which is the one it should touch.
    fn broken_link(&self, cluster: &[usize]) -> Option<(usize, usize)> {
        cluster.iter().find_map(|&part| {
            let base = self.groups.base(part).filter(|base| !has(cluster, *base))?;
            Some((part, base))
        })
    }

    fn nearest_outside(&self, cluster: &[usize]) -> Result<Nearest, String> {
        let mut pairs: Vec<(f64, usize, usize)> = (0..self.parts.len())
            .filter(|other| !has(cluster, *other))
            .flat_map(|other| cluster.iter().map(move |&part| (part, other)))
            .map(|(part, other)| {
                let distance = box_distance(&self.bounds[part], &self.bounds[other]);
                (distance, part, other)
            })
            .collect();
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut nearest: Option<Nearest> = None;
        for (closest_possible, part, other) in pairs {
            let best = nearest
                .as_ref()
                .map_or(f64::INFINITY, |best| best.gap.distance);
            if closest_possible >= best {
                break;
            }
            let gap = self.gap(part, other)?;
            if gap.distance < best {
                nearest = Some(Nearest { part, other, gap });
            }
        }
        nearest.ok_or_else(|| "a part has no surface".to_owned())
    }

    fn floating_warning(&self, cluster: &[usize], nearest: &Nearest, link: &str) -> Warning {
        let Nearest { part, other, gap } = nearest;
        let way = subtract(gap.to, gap.from);
        let aliases: Vec<String> = cluster.iter().map(|part| self.quoted(*part)).collect();
        let problem = match aliases.as_slice() {
            [alias] => format!("{alias} does not touch any other part"),
            _ => format!(
                "{} touch each other, but not the rest of the model",
                aliases.join(", ")
            ),
        };
        let base = self.quoted(*other);
        let way_text = describe_way(way);
        let target = if cluster.len() == 1 {
            format!("{link} {base}, {way_text}")
        } else {
            format!(
                "From {}: {} {base}, {way_text}",
                self.quoted(*part),
                link.to_lowercase()
            )
        };
        // Moving the first base brings along the parts that follow it.
        let root = self
            .groups
            .with_bases(*part)
            .take_while(|base| has(cluster, *base))
            .last()
            .unwrap_or(*part);
        let back = way.map(|value| -value);
        let moves = [
            Move::new(root, *other, way),
            Move::new(*part, *other, way),
            Move::new(*other, *part, back),
        ];
        Warning {
            kind: WarningKind::Floating,
            part_ids: self.ids(cluster),
            message: format!("{problem}. {target}. {}", self.fix(&moves)),
        }
    }

    fn find_hidden(&self, warnings: &mut Vec<Warning>) -> Result<(), String> {
        let volumes: Vec<f64> = (0..self.parts.len())
            .map(|part| self.volume(part))
            .collect();
        let mut backend = None;
        for (inner, volume) in volumes.iter().enumerate() {
            let mut worst: Option<(f64, usize)> = None;
            for (outer, outer_volume) in volumes.iter().enumerate() {
                // Of two equal parts, only the last one is hidden.
                let is_smaller = volume < outer_volume || (volume == outer_volume && inner > outer);
                let most = shared_box_volume(&self.bounds[inner], &self.bounds[outer]);
                if inner == outer || !is_smaller || most < volume * MIN_HIDDEN_SHARE {
                    continue;
                }
                self.check_time()?;
                let backend = match &backend {
                    Some(backend) => backend,
                    None => backend.insert(self.start_backend()?),
                };
                let shared = backend
                    .intersect(&[self.model_solid(inner), self.model_solid(outer)])
                    .map_err(|error| match error {
                        BooleanError::TimedOut | BooleanError::Cancelled => self.stop_reason(),
                        _ => format!(
                            "could not compare {} with {}: {error}",
                            self.quoted(inner),
                            self.quoted(outer)
                        ),
                    })?;
                let share = shared.volume() / volume;
                if share >= MIN_HIDDEN_SHARE && worst.is_none_or(|(worst, _)| share > worst) {
                    worst = Some((share, outer));
                }
            }
            if let Some((share, outer)) = worst {
                warnings.push(self.hidden_warning(inner, outer, share));
            }
        }
        Ok(())
    }

    fn start_backend(&self) -> Result<ManifoldBackend, String> {
        let left = self.time.saturating_sub(self.start.elapsed());
        ManifoldBackend::with_limits(left, self.cancellation)
            .map_err(|error| format!("could not start the engine: {error}"))
    }

    /// The shape of a part in the model. Only its volume is used, so the light can be wrong.
    fn model_solid(&self, part: usize) -> Solid {
        let mut solid = Solid::clone(&self.parts[part].solid);
        solid.positions = self.parts[part].model_points().collect();
        solid
    }

    fn hidden_warning(&self, inner: usize, outer: usize, share: f64) -> Warning {
        let way = shortest_way_out(&self.bounds[inner], &self.bounds[outer]);
        let back = way.map(|value| -value);
        let moves = [Move::new(inner, outer, way), Move::new(outer, inner, back)];
        // Rounding could turn a part that still shows into 100 %.
        let percent = (share * 100.0 + 1e-6).floor().min(100.0);
        Warning {
            kind: WarningKind::Overlap,
            part_ids: self.ids(&[inner, outer]),
            message: format!(
                "{} is {percent} % inside {}, so it hardly shows. \
                 The shortest way out is {}. {}",
                self.quoted(inner),
                self.quoted(outer),
                describe_way(way),
                self.fix(&moves)
            ),
        }
    }

    /// Explains the first move that does not place a part on one that follows it.
    fn fix(&self, moves: &[Move]) -> String {
        moves
            .iter()
            .find(|option| {
                let mut bases = self.groups.with_bases(option.base);
                bases.all(|base| base != option.part)
            })
            .map_or_else(String::new, |option| {
                describe_move(self.parts, option, &suggest(self.parts, option))
            })
    }

    fn ids(&self, parts: &[usize]) -> Vec<String> {
        parts
            .iter()
            .map(|part| self.parts[*part].id.clone())
            .collect()
    }

    fn quoted(&self, part: usize) -> String {
        format!("'{}'", self.parts[part].alias)
    }
}

/// Tells whether a part is in a cluster, which is always in order.
fn has(cluster: &[usize], part: usize) -> bool {
    cluster.binary_search(&part).is_ok()
}

/// The limits around some limits. Without any, a model with no size at the origin.
pub fn join_bounds(bounds: &[Bounds]) -> Bounds {
    if bounds.is_empty() {
        return Bounds {
            min: [0.0; 3],
            max: [0.0; 3],
        };
    }
    Bounds::around(bounds.iter().flat_map(|bounds| [bounds.min, bounds.max]))
}

fn box_distance(a: &Bounds, b: &Bounds) -> f64 {
    let gap = |axis: usize| {
        (a.min[axis] - b.max[axis])
            .max(b.min[axis] - a.max[axis])
            .max(0.0)
    };
    (0..3).map(|axis| gap(axis) * gap(axis)).sum::<f64>().sqrt()
}

fn shared_box_volume(a: &Bounds, b: &Bounds) -> f64 {
    (0..3)
        .map(|axis| (a.max[axis].min(b.max[axis]) - a.min[axis].max(b.min[axis])).max(0.0))
        .product()
}

fn is_box_inside(inner: &Bounds, outer: &Bounds) -> bool {
    (0..3).all(|axis| inner.min[axis] >= outer.min[axis] && inner.max[axis] <= outer.max[axis])
}

/// The shortest move along one axis that takes a box out of another one, until they only touch.
fn shortest_way_out(inner: &Bounds, outer: &Bounds) -> Point {
    let options = [2, 0, 1].into_iter().flat_map(|axis| {
        [
            (axis, outer.max[axis] - inner.min[axis]),
            (axis, outer.min[axis] - inner.max[axis]),
        ]
    });
    let shortest = options.reduce(|best, next| {
        // With equal distances the first one wins, which is up.
        if next.1.abs() < best.1.abs() - MIN_CONTACT_GAP {
            next
        } else {
            best
        }
    });
    let mut way = [0.0; 3];
    if let Some((axis, distance)) = shortest {
        way[axis] = distance;
    }
    way
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use meshaix_geometry::Cancellation;

    use super::{MAX_WARNINGS, Warning, WarningKind, check_parts_within, limit_warnings};
    use crate::Scene;

    #[test]
    fn never_leaves_out_that_the_checks_did_not_finish() {
        let warning = |kind| Warning {
            kind,
            part_ids: vec!["part_1".to_owned()],
            message: String::new(),
        };
        let mut warnings = vec![warning(WarningKind::Floating); MAX_WARNINGS];
        warnings.push(warning(WarningKind::Incomplete));
        let (kept, left_out) = limit_warnings(warnings, [&["part_1"], &[]]);
        assert_eq!(kept[0].kind, WarningKind::Incomplete);
        assert_eq!((kept.len(), left_out), (MAX_WARNINGS, 1));
    }

    #[test]
    fn says_when_there_was_no_time_to_check() {
        let mut scene = Scene::default();
        scene
            .set_parts(include_str!("../../../examples/table.json"))
            .expect("table");
        let warnings = check_parts_within(scene.parts(), &Cancellation::default(), Duration::ZERO);
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].kind, WarningKind::Incomplete);
    }
}
