use crate::{Mesh, Vertex};

const CORNERS: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];

struct Face {
    normal: [f32; 3],
    u_axis: [f32; 3],
    v_axis: [f32; 3],
}

const FACES: [Face; 6] = [
    Face {
        normal: [1.0, 0.0, 0.0],
        u_axis: [0.0, 1.0, 0.0],
        v_axis: [0.0, 0.0, 1.0],
    },
    Face {
        normal: [-1.0, 0.0, 0.0],
        u_axis: [0.0, -1.0, 0.0],
        v_axis: [0.0, 0.0, 1.0],
    },
    Face {
        normal: [0.0, 1.0, 0.0],
        u_axis: [-1.0, 0.0, 0.0],
        v_axis: [0.0, 0.0, 1.0],
    },
    Face {
        normal: [0.0, -1.0, 0.0],
        u_axis: [1.0, 0.0, 0.0],
        v_axis: [0.0, 0.0, 1.0],
    },
    Face {
        normal: [0.0, 0.0, 1.0],
        u_axis: [1.0, 0.0, 0.0],
        v_axis: [0.0, 1.0, 0.0],
    },
    Face {
        normal: [0.0, 0.0, -1.0],
        u_axis: [-1.0, 0.0, 0.0],
        v_axis: [0.0, 1.0, 0.0],
    },
];

fn face_vertex(face: &Face, uv: [f32; 2]) -> Vertex {
    let position = std::array::from_fn(|axis| {
        face.normal[axis] * 0.5
            + face.u_axis[axis] * (uv[0] - 0.5)
            + face.v_axis[axis] * (uv[1] - 0.5)
    });
    Vertex {
        position,
        normal: face.normal,
        uv,
    }
}

/// Builds a 1 m cube centered at the origin.
pub fn unit_cube() -> Mesh {
    // Corners are not shared between faces, so each face keeps its own normal and UVs.
    let vertices = FACES
        .iter()
        .flat_map(|face| CORNERS.map(|uv| face_vertex(face, uv)))
        .collect();
    let indices = (0..FACES.len() as u32)
        .flat_map(|face| [0, 1, 2, 0, 2, 3].map(|corner| face * 4 + corner))
        .collect();
    Mesh { vertices, indices }
}
