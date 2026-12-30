use std::collections::HashMap;

use crate::vector::face_normal;
use crate::{Mesh, Solid, Vertex};

/// Finer differences are rounding noise, and would keep equal vertices apart.
const NORMAL_STEPS: f64 = 100_000.0;
const UV_STEPS_PER_METER: f64 = 1_000_000.0;

fn round_to(value: f64, steps: f64) -> f64 {
    (value * steps).round() / steps
}

/// Adding zero turns -0.0 into 0.0, which have different bits.
fn to_f32<const N: usize>(values: [f64; N]) -> [f32; N] {
    values.map(|value| value as f32 + 0.0)
}

fn vertex_bits(vertex: &Vertex) -> [u32; 8] {
    let [x, y, z] = vertex.position.map(f32::to_bits);
    let [nx, ny, nz] = vertex.normal.map(f32::to_bits);
    let [u, v] = vertex.uv.map(f32::to_bits);
    [x, y, z, nx, ny, nz, u, v]
}

/// Converts a solid into a mesh sharing equal vertices.
pub fn shaded_mesh(solid: &Solid) -> Mesh {
    let mut vertices = Vec::new();
    let mut indices = Vec::with_capacity(solid.triangles.len() * 3);
    let mut known = HashMap::new();
    for ((triangle, normals), uvs) in solid.triangles.iter().zip(&solid.normals).zip(&solid.uvs) {
        let corners = triangle.map(|index| solid.positions[index as usize]);
        let facing = face_normal(corners);
        // Cuts can leave triangles without area, which cannot be seen or shaded.
        if facing.iter().any(|value| value.is_nan()) {
            continue;
        }
        for ((position, normal), uv) in corners.into_iter().zip(normals).zip(uvs) {
            let normal = normal.map(|value| round_to(value, NORMAL_STEPS));
            let vertex = Vertex {
                position: to_f32(position),
                normal: to_f32(normal),
                uv: to_f32(uv.map(|value| round_to(value, UV_STEPS_PER_METER))),
            };
            let index = *known.entry(vertex_bits(&vertex)).or_insert_with(|| {
                vertices.push(vertex);
                vertices.len() as u32 - 1
            });
            indices.push(index);
        }
    }
    Mesh { vertices, indices }
}
