use crate::Solid;
use crate::vector::{Vector, cross, dot, normalize, subtract};

/// Cosine of about 8 degrees. A triangle tilted more than this is not on its face.
const MIN_ALIGNMENT: f64 = 0.99;

/// A triangle of an original solid, with the direction it faces at each corner.
struct Piece {
    corners: [Vector; 3],
    normals: [Vector; 3],
}

impl Piece {
    /// Points away from the triangle, and is twice as long as its area.
    fn cross(&self) -> Vector {
        let [a, b, c] = self.corners;
        cross(subtract(b, a), subtract(c, a))
    }

    /// How much each corner counts at a point, or `None` for a triangle without area.
    fn weights(&self, point: Vector) -> Option<Vector> {
        let [a, b, c] = self.corners;
        let normal = self.cross();
        let size = dot(normal, normal);
        if size == 0.0 {
            return None;
        }
        let weight = |start: Vector, end: Vector| {
            dot(cross(subtract(end, start), subtract(point, start)), normal) / size
        };
        Some([weight(b, c), weight(c, a), weight(a, b)])
    }
}

/// The triangles of an original flat face.
#[derive(Default)]
struct Facet {
    pieces: Vec<Piece>,
    /// Sum of the cross products, which points where the face looks.
    direction: Vector,
    has_curved_light: bool,
}

impl Facet {
    fn add(&mut self, piece: Piece, facing: f64) {
        let first = self
            .pieces
            .first()
            .map_or(piece.normals[0], |first| first.normals[0]);
        self.has_curved_light |= piece.normals.iter().any(|normal| *normal != first);
        let direction = piece.cross();
        self.direction =
            std::array::from_fn(|axis| self.direction[axis] + direction[axis] * facing);
        self.pieces.push(piece);
    }

    fn normal_at(&self, point: Vector) -> Option<Vector> {
        if !self.has_curved_light {
            return Some(self.pieces.first()?.normals[0]);
        }
        let lowest = |weights: &Vector| weights.iter().copied().fold(f64::INFINITY, f64::min);
        let (piece, weights) = self
            .pieces
            .iter()
            .filter_map(|piece| Some((piece, piece.weights(point)?)))
            .max_by(|(_, a), (_, b)| lowest(a).total_cmp(&lowest(b)))?;
        // Rounding can leave the point just outside, where the normal must not keep turning.
        let weights = weights.map(|weight| weight.max(0.0));
        Some(normalize(std::array::from_fn(|axis| {
            (0..3)
                .map(|corner| piece.normals[corner][axis] * weights[corner])
                .sum()
        })))
    }
}

/// The original faces of every solid in an operation, to find the normals of what is left.
///
/// The library can also carry normals, but it mixes them up where a solid touches itself.
#[derive(Default)]
pub struct Surfaces {
    facets: Vec<Facet>,
}

impl Surfaces {
    /// Adds the faces of a solid and returns the number of its first one.
    ///
    /// `facing` is -1 for a solid that is removed, because its faces end up inside out.
    pub fn add(&mut self, solid: &Solid, facing: f64) -> usize {
        let first = self.facets.len();
        for ((triangle, normals), facet) in solid
            .triangles
            .iter()
            .zip(&solid.normals)
            .zip(&solid.facets)
        {
            let index = first + *facet as usize;
            if index >= self.facets.len() {
                self.facets.resize_with(index + 1, Facet::default);
            }
            let piece = Piece {
                corners: triangle.map(|vertex| solid.positions[vertex as usize]),
                normals: normals.map(|normal| normal.map(|value| value * facing)),
            };
            self.facets[index].add(piece, facing);
        }
        first
    }

    /// The normals of a triangle cut from a face, or `None` if it is not on that face.
    pub fn normals_of(&self, facet: usize, corners: [Vector; 3]) -> Option<[Vector; 3]> {
        let facet = self.facets.get(facet)?;
        let [a, b, c] = corners;
        let direction = cross(subtract(b, a), subtract(c, a));
        let lengths = (dot(direction, direction) * dot(facet.direction, facet.direction)).sqrt();
        if dot(direction, facet.direction) < MIN_ALIGNMENT * lengths {
            return None;
        }
        let [a, b, c] = corners.map(|corner| facet.normal_at(corner));
        Some([a?, b?, c?])
    }
}
