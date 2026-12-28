//! Geometry engine of MeshAIX, independent of the app shell and the interface.

mod boolean;
mod maix;
mod mesh;
mod shading;
mod solid;

pub use boolean::{BooleanBackend, BooleanError, ManifoldBackend};
pub use maix::{DecodeError, EncodeError, decode_maix, encode_maix};
pub use mesh::{Mesh, Vertex};
pub use shading::flat_shaded_mesh;
pub use solid::{Solid, cuboid};
