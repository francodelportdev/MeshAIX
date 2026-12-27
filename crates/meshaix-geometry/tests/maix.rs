use meshaix_geometry::{DecodeError, Mesh, Vertex, decode_maix, encode_maix, unit_cube};
use serde::Deserialize;

const CUBE_MAIX: &[u8] = include_bytes!("fixtures/cube.maix");
const CUBE_JSON: &str = include_str!("fixtures/cube.json");

#[derive(Deserialize)]
struct ExpectedMesh {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

fn expected_cube() -> Mesh {
    let expected: ExpectedMesh = serde_json::from_str(CUBE_JSON).unwrap();
    assert_eq!(expected.positions.len(), expected.normals.len());
    assert_eq!(expected.positions.len(), expected.uvs.len());
    let vertices = expected
        .positions
        .into_iter()
        .zip(expected.normals)
        .zip(expected.uvs)
        .map(|((position, normal), uv)| Vertex {
            position,
            normal,
            uv,
        })
        .collect();
    Mesh {
        vertices,
        indices: expected.indices,
    }
}

fn cube_with_word(offset: usize, word: [u8; 4]) -> Vec<u8> {
    let mut bytes = CUBE_MAIX.to_vec();
    bytes[offset..offset + 4].copy_from_slice(&word);
    bytes
}

#[test]
fn decodes_the_shared_example() {
    assert_eq!(decode_maix(CUBE_MAIX), Ok(expected_cube()));
}

#[test]
fn encodes_the_cube_as_the_shared_example() {
    assert_eq!(unit_cube(), expected_cube());
    assert_eq!(
        decode_maix(&encode_maix(&unit_cube()).unwrap()),
        Ok(expected_cube())
    );
}

#[test]
fn rejects_a_wrong_magic() {
    let bytes = cube_with_word(0, *b"NOPE");
    assert_eq!(decode_maix(&bytes), Err(DecodeError::WrongMagic));
}

#[test]
fn rejects_an_unsupported_version() {
    let bytes = cube_with_word(4, 2u32.to_le_bytes());
    assert_eq!(
        decode_maix(&bytes),
        Err(DecodeError::UnsupportedVersion { version: 2 })
    );
}

#[test]
fn rejects_data_cut_at_any_point() {
    for length in 0..CUBE_MAIX.len() {
        assert!(decode_maix(&CUBE_MAIX[..length]).is_err(), "{length} bytes");
    }
}

#[test]
fn rejects_counts_larger_than_the_data() {
    let bytes = cube_with_word(8, u32::MAX.to_le_bytes());
    assert!(matches!(
        decode_maix(&bytes),
        Err(DecodeError::WrongLength { .. })
    ));
}

#[test]
fn rejects_an_index_out_of_range() {
    let bytes = cube_with_word(CUBE_MAIX.len() - 4, 24u32.to_le_bytes());
    assert_eq!(
        decode_maix(&bytes),
        Err(DecodeError::IndexOutOfRange {
            index: 24,
            vertex_count: 24
        })
    );
}
