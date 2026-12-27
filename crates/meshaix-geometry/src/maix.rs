use std::error::Error;
use std::fmt;

use crate::{Mesh, Vertex};

const MAGIC: [u8; 4] = *b"MAIX";
const VERSION: u32 = 1;
const HEADER_BYTES: usize = 16;
const VERTEX_BYTES: u64 = 32;
const INDEX_BYTES: u64 = 4;

/// Why a mesh cannot be written in the MAIX format.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EncodeError {
    TooManyElements { count: usize },
}

impl fmt::Display for EncodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManyElements { count } => {
                write!(f, "mesh has {count} elements, more than MAIX can store")
            }
        }
    }
}

impl Error for EncodeError {}

/// Why some bytes are not a valid MAIX mesh.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecodeError {
    WrongMagic,
    UnsupportedVersion { version: u32 },
    WrongLength { expected: u64, actual: u64 },
    IndexOutOfRange { index: u32, vertex_count: u32 },
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongMagic => write!(f, "not a MAIX mesh"),
            Self::UnsupportedVersion { version } => {
                write!(f, "unsupported MAIX version {version}, expected {VERSION}")
            }
            Self::WrongLength { expected, actual } => {
                write!(f, "MAIX mesh has {actual} bytes, expected {expected}")
            }
            Self::IndexOutOfRange {
                index,
                vertex_count,
            } => write!(
                f,
                "MAIX index {index} is out of range for {vertex_count} vertices"
            ),
        }
    }
}

impl Error for DecodeError {}

fn to_count(count: usize) -> Result<u32, EncodeError> {
    u32::try_from(count).map_err(|_| EncodeError::TooManyElements { count })
}

/// Writes a mesh in the MAIX binary format.
pub fn encode_maix(mesh: &Mesh) -> Result<Vec<u8>, EncodeError> {
    let header = [
        VERSION,
        to_count(mesh.vertices.len())?,
        to_count(mesh.indices.len())?,
    ];
    let positions = mesh.vertices.iter().flat_map(|vertex| vertex.position);
    let normals = mesh.vertices.iter().flat_map(|vertex| vertex.normal);
    let uvs = mesh.vertices.iter().flat_map(|vertex| vertex.uv);

    let mut bytes = MAGIC.to_vec();
    bytes.extend(header.into_iter().flat_map(u32::to_le_bytes));
    bytes.extend(
        positions
            .chain(normals)
            .chain(uvs)
            .flat_map(f32::to_le_bytes),
    );
    bytes.extend(mesh.indices.iter().copied().flat_map(u32::to_le_bytes));
    Ok(bytes)
}

fn check_length(expected: u64, bytes: &[u8]) -> Result<(), DecodeError> {
    let actual = bytes.len() as u64;
    if actual != expected {
        return Err(DecodeError::WrongLength { expected, actual });
    }
    Ok(())
}

fn read_vertex(floats: &[f32], vertex_count: usize, vertex: usize) -> Vertex {
    let normals = vertex_count * 3;
    let uvs = vertex_count * 6;
    Vertex {
        position: std::array::from_fn(|axis| floats[vertex * 3 + axis]),
        normal: std::array::from_fn(|axis| floats[normals + vertex * 3 + axis]),
        uv: std::array::from_fn(|axis| floats[uvs + vertex * 2 + axis]),
    }
}

/// Reads a mesh from the MAIX binary format, rejecting malformed data.
pub fn decode_maix(bytes: &[u8]) -> Result<Mesh, DecodeError> {
    if !bytes.starts_with(&MAGIC) {
        return Err(DecodeError::WrongMagic);
    }
    let (words, _) = bytes.as_chunks::<4>();
    let [_, version, vertex_count, index_count, ..] = *words else {
        return Err(DecodeError::WrongLength {
            expected: HEADER_BYTES as u64,
            actual: bytes.len() as u64,
        });
    };
    let version = u32::from_le_bytes(version);
    if version != VERSION {
        return Err(DecodeError::UnsupportedVersion { version });
    }
    let vertex_count = u32::from_le_bytes(vertex_count);
    let index_count = u32::from_le_bytes(index_count);
    let expected = HEADER_BYTES as u64
        + u64::from(vertex_count) * VERTEX_BYTES
        + u64::from(index_count) * INDEX_BYTES;
    check_length(expected, bytes)?;

    let body = &words[HEADER_BYTES / 4..];
    let (float_words, index_words) = body.split_at(body.len() - index_count as usize);
    let floats: Vec<f32> = float_words.iter().map(|w| f32::from_le_bytes(*w)).collect();
    let indices: Vec<u32> = index_words.iter().map(|w| u32::from_le_bytes(*w)).collect();
    if let Some(&index) = indices.iter().find(|&&index| index >= vertex_count) {
        return Err(DecodeError::IndexOutOfRange {
            index,
            vertex_count,
        });
    }
    let vertices = (0..vertex_count as usize)
        .map(|vertex| read_vertex(&floats, vertex_count as usize, vertex))
        .collect();
    Ok(Mesh { vertices, indices })
}
