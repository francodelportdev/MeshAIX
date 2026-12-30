use crate::Solid;
use crate::texture::{Uv, planar_uv};
use crate::vector::{Vector, cross, dot, face_normal, normalize, subtract};

/// Cosine of about 8 degrees. A triangle tilted more than this is not on its face.
const MIN_ALIGNMENT: f64 = 0.99;

/// Larger differences mean that the texture bends inside a face, in meters.
const MAX_UV_ERROR: f64 = 1e-7;

/// A triangle of an original solid, with the direction and the texture at each corner.
struct Piece {
    corners: [Vector; 3],
    normals: [Vector; 3],
    uvs: [Uv; 3],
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

    fn uv_at(&self, weights: Vector) -> Uv {
        std::array::from_fn(|axis| {
            (0..3)
                .map(|corner| self.uvs[corner][axis] * weights[corner])
                .sum()
        })
    }
}

/// What a cut keeps from the original surface, at each corner of a triangle.
pub struct SurfaceCorners {
    pub normals: [Vector; 3],
    pub uvs: [Uv; 3],
}

impl SurfaceCorners {
    /// The surface of a triangle on its own.
    pub fn flat(corners: [Vector; 3]) -> Self {
        let normal = face_normal(corners);
        Self {
            normals: [normal; 3],
            uvs: corners.map(|corner| planar_uv(corner, normal)),
        }
    }
}

/// The triangles of an original flat face.
#[derive(Default)]
struct Facet {
    pieces: Vec<Piece>,
    /// Sum of the cross products, which points where the face looks.
    direction: Vector,
    has_curved_light: bool,
    /// A triangle that gives the texture of the whole face, to avoid searching the others.
    texture_piece: Option<usize>,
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

    /// Finds the triangle that contains a point, or the closest to doing so.
    fn piece_at(&self, point: Vector) -> Option<(&Piece, Vector)> {
        let lowest = |weights: &Vector| weights.iter().copied().fold(f64::INFINITY, f64::min);
        self.pieces
            .iter()
            .filter_map(|piece| Some((piece, piece.weights(point)?)))
            .max_by(|(_, a), (_, b)| lowest(a).total_cmp(&lowest(b)))
    }

    /// Looks for a triangle that gives the right texture on all the others.
    fn find_texture_piece(&mut self) {
        let size = |piece: &Piece| {
            let cross = piece.cross();
            dot(cross, cross)
        };
        let sizes = self.pieces.iter().map(size).enumerate();
        let largest = sizes.max_by(|(_, a), (_, b)| a.total_cmp(b));
        self.texture_piece = largest.map(|(index, _)| index).filter(|&index| {
            let largest = &self.pieces[index];
            self.pieces.iter().all(|piece| {
                piece.corners.iter().zip(piece.uvs).all(|(corner, uv)| {
                    largest.weights(*corner).is_some_and(|weights| {
                        let [u, v] = largest.uv_at(weights);
                        (u - uv[0]).abs() <= MAX_UV_ERROR && (v - uv[1]).abs() <= MAX_UV_ERROR
                    })
                })
            })
        });
    }

    fn uv_at(&self, point: Vector) -> Option<Uv> {
        if let Some(index) = self.texture_piece {
            let piece = &self.pieces[index];
            return Some(piece.uv_at(piece.weights(point)?));
        }
        let (piece, weights) = self.piece_at(point)?;
        Some(piece.uv_at(weights))
    }

    fn normal_at(&self, point: Vector) -> Option<Vector> {
        if !self.has_curved_light {
            return Some(self.pieces.first()?.normals[0]);
        }
        let (piece, weights) = self.piece_at(point)?;
        // Rounding can leave the point just outside, where the normal must not keep turning.
        let weights = weights.map(|weight| weight.max(0.0));
        Some(normalize(std::array::from_fn(|axis| {
            (0..3)
                .map(|corner| piece.normals[corner][axis] * weights[corner])
                .sum()
        })))
    }
}

/// The original faces of every solid in an operation, to find the light and the texture of what is left.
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
        for (((triangle, normals), uvs), facet) in solid
            .triangles
            .iter()
            .zip(&solid.normals)
            .zip(&solid.uvs)
            .zip(&solid.facets)
        {
            let index = first + *facet as usize;
            if index >= self.facets.len() {
                self.facets.resize_with(index + 1, Facet::default);
            }
            let piece = Piece {
                corners: triangle.map(|vertex| solid.positions[vertex as usize]),
                normals: normals.map(|normal| normal.map(|value| value * facing)),
                // Seen from the other side, the texture would read mirrored.
                uvs: uvs.map(|[u, v]| [u * facing, v]),
            };
            self.facets[index].add(piece, facing);
        }
        for facet in &mut self.facets[first..] {
            facet.find_texture_piece();
        }
        first
    }

    /// The surface of a triangle cut from a face, or `None` if it is not on that face.
    pub fn corners_of(&self, facet: usize, corners: [Vector; 3]) -> Option<SurfaceCorners> {
        let facet = self.facets.get(facet)?;
        let [a, b, c] = corners;
        let direction = cross(subtract(b, a), subtract(c, a));
        let lengths = (dot(direction, direction) * dot(facet.direction, facet.direction)).sqrt();
        if dot(direction, facet.direction) < MIN_ALIGNMENT * lengths {
            return None;
        }
        let [a, b, c] = corners.map(|corner| facet.normal_at(corner));
        let normals = [a?, b?, c?];
        let [a, b, c] = corners.map(|corner| facet.uv_at(corner));
        Some(SurfaceCorners {
            normals,
            uvs: [a?, b?, c?],
        })
    }
}
