//! Geometry engine of MeshAIX, independent of the app shell and the interface.

mod cube;
mod maix;
mod mesh;

pub use cube::unit_cube;
pub use maix::{DecodeError, EncodeError, decode_maix, encode_maix};
pub use mesh::{Mesh, Vertex};
