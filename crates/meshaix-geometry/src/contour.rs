use std::error::Error;
use std::fmt;

/// Shorter sides are below what the engine can place reliably, in meters.
const MIN_SIDE: f64 = 0.0001;
/// Checks use whole nanometers, because rounding errors could hide a crossing.
const GRID_PER_METER: f64 = 1e9;
/// Twice the area of a square with sides of `MIN_SIDE`, in grid units.
const MIN_DOUBLE_AREA: i128 = 20_000_000_000;

type GridPoint = [i128; 2];

/// Why a list of points is not a valid contour. Numbers are positions in the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContourError {
    TooFewPoints,
    ShortSide { start: usize, end: usize },
    DoublesBack { corner: usize },
    Crossing { first: usize, second: usize },
    NoArea,
}

impl fmt::Display for ContourError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooFewPoints => write!(f, "needs at least 3 different points"),
            Self::ShortSide { start, end } => write!(
                f,
                "points {start} and {end} must be at least {MIN_SIDE} m apart, counting from 0"
            ),
            Self::DoublesBack { corner } => write!(
                f,
                "the outline turns back over itself at point {corner}, counting from 0"
            ),
            Self::Crossing { first, second } => write!(
                f,
                "the side that starts at point {first} crosses or touches the side \
                 that starts at point {second}, counting from 0"
            ),
            Self::NoArea => write!(f, "the outline must enclose an area"),
        }
    }
}

impl Error for ContourError {}

/// A closed outline that does not cross itself, stored counterclockwise.
#[derive(Clone, Debug, PartialEq)]
pub struct Contour {
    points: Vec<[f64; 2]>,
    triangles: Vec<[u32; 3]>,
}

impl Contour {
    /// Checks an outline given in either direction. The first point may be repeated at the end.
    pub fn new(mut points: Vec<[f64; 2]>) -> Result<Self, ContourError> {
        if points.len() > 1 && points.first() == points.last() {
            points.pop();
        }
        if points.len() < 3 {
            return Err(ContourError::TooFewPoints);
        }
        check_sides(&points)?;
        let mut grid: Vec<GridPoint> = points.iter().copied().map(to_grid).collect();
        check_corners(&grid)?;
        check_crossings(&grid)?;

        let double_area = double_area(&grid);
        if double_area.abs() < MIN_DOUBLE_AREA {
            return Err(ContourError::NoArea);
        }
        if double_area < 0 {
            points.reverse();
            grid.reverse();
        }
        let triangles = triangulate(&grid).ok_or(ContourError::NoArea)?;
        Ok(Self { points, triangles })
    }

    /// The corners, counterclockwise.
    pub fn points(&self) -> &[[f64; 2]] {
        &self.points
    }

    /// Triangles that fill the outline, counterclockwise.
    pub fn triangles(&self) -> &[[u32; 3]] {
        &self.triangles
    }
}

fn to_grid(point: [f64; 2]) -> GridPoint {
    point.map(|value| (value * GRID_PER_METER).round() as i128)
}

/// Positive when the points turn left, negative when they turn right.
fn turn(a: GridPoint, b: GridPoint, c: GridPoint) -> i128 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn double_area(points: &[GridPoint]) -> i128 {
    points
        .windows(2)
        .map(|side| turn(points[0], side[0], side[1]))
        .sum()
}

fn check_sides(points: &[[f64; 2]]) -> Result<(), ContourError> {
    for (start, a) in points.iter().enumerate() {
        let end = (start + 1) % points.len();
        let [x, y] = [points[end][0] - a[0], points[end][1] - a[1]];
        // The margin accepts sides of exactly the minimum, which rounding may shorten.
        if x * x + y * y < MIN_SIDE * MIN_SIDE * 0.999_999 {
            return Err(ContourError::ShortSide { start, end });
        }
    }
    Ok(())
}

fn check_corners(points: &[GridPoint]) -> Result<(), ContourError> {
    let count = points.len();
    for corner in 0..count {
        let before = points[(corner + count - 1) % count];
        let [here, after] = [points[corner], points[(corner + 1) % count]];
        let direction = (here[0] - before[0]) * (after[0] - here[0])
            + (here[1] - before[1]) * (after[1] - here[1]);
        if turn(before, here, after) == 0 && direction < 0 {
            return Err(ContourError::DoublesBack { corner });
        }
    }
    Ok(())
}

fn check_crossings(points: &[GridPoint]) -> Result<(), ContourError> {
    let count = points.len();
    let side = |start: usize| [points[start], points[(start + 1) % count]];
    for first in 0..count {
        for second in first + 2..count {
            let are_neighbors = first == 0 && second == count - 1;
            if !are_neighbors && sides_touch(side(first), side(second)) {
                return Err(ContourError::Crossing { first, second });
            }
        }
    }
    Ok(())
}

fn sides_touch([a, b]: [GridPoint; 2], [c, d]: [GridPoint; 2]) -> bool {
    let ranges_overlap = (0..2).all(|axis| {
        a[axis].min(b[axis]) <= c[axis].max(d[axis]) && c[axis].min(d[axis]) <= a[axis].max(b[axis])
    });
    ranges_overlap
        && turn(a, b, c).signum() * turn(a, b, d).signum() <= 0
        && turn(c, d, a).signum() * turn(c, d, b).signum() <= 0
}

/// Cuts one corner at a time until only a triangle is left.
fn triangulate(points: &[GridPoint]) -> Option<Vec<[u32; 3]>> {
    let mut remaining: Vec<usize> = (0..points.len()).collect();
    let mut triangles = Vec::with_capacity(points.len() - 2);
    while remaining.len() >= 3 {
        let corner = (0..remaining.len()).find(|corner| can_cut(points, &remaining, *corner))?;
        triangles.push(corner_triangle(&remaining, corner).map(|index| index as u32));
        remaining.remove(corner);
    }
    Some(triangles)
}

fn corner_triangle(remaining: &[usize], corner: usize) -> [usize; 3] {
    let count = remaining.len();
    [
        remaining[(corner + count - 1) % count],
        remaining[corner],
        remaining[(corner + 1) % count],
    ]
}

fn can_cut(points: &[GridPoint], remaining: &[usize], corner: usize) -> bool {
    let triangle = corner_triangle(remaining, corner);
    let [a, b, c] = triangle.map(|index| points[index]);
    if turn(a, b, c) <= 0 {
        return false;
    }
    // A point on the new side also blocks the cut, or a flat triangle would be left.
    remaining
        .iter()
        .filter(|index| !triangle.contains(index))
        .map(|index| points[*index])
        .all(|point| turn(a, b, point) < 0 || turn(b, c, point) < 0 || turn(c, a, point) < 0)
}
