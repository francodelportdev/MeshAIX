use crate::{Mesh, Solid, Vertex};

fn subtract(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|axis| a[axis] - b[axis])
}

fn face_normal([a, b, c]: [[f64; 3]; 3]) -> [f64; 3] {
    let u = subtract(b, a);
    let v = subtract(c, a);
    let normal = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let length = normal.iter().map(|n| n * n).sum::<f64>().sqrt();
    normal.map(|n| n / length)
}

/// Projects a point along the axis its face looks at the most, one texture tile per meter.
fn box_uv([x, y, z]: [f64; 3], normal: [f64; 3]) -> [f64; 2] {
    let [nx, ny, nz] = normal.map(f64::abs);
    if nz >= nx && nz >= ny {
        return [x * normal[2].signum(), y];
    }
    if nx >= ny {
        return [y * normal[0].signum(), z];
    }
    [-x * normal[1].signum(), z]
}

/// Converts a solid into a mesh with sharp edges and box-projected UVs.
pub fn flat_shaded_mesh(solid: &Solid) -> Mesh {
    // Vertices are not shared between triangles, so normals never blend across an edge.
    let vertices: Vec<Vertex> = solid
        .triangles
        .iter()
        .flat_map(|triangle| {
            let corners = triangle.map(|index| solid.positions[index as usize]);
            let normal = face_normal(corners);
            corners.map(|position| Vertex {
                position: position.map(|value| value as f32),
                normal: normal.map(|value| value as f32),
                uv: box_uv(position, normal).map(|value| value as f32),
            })
        })
        .collect();
    let indices = (0u32..).take(vertices.len()).collect();
    Mesh { vertices, indices }
}
