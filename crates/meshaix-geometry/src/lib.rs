//! Geometry engine of MeshAIX, independent of the app shell and the interface.

mod boolean;
mod build;
mod contour;
mod hollow;
mod lathe;
mod limits;
mod maix;
mod mesh;
mod outline;
mod profile;
mod recipe;
mod repeat;
mod round;
mod shading;
mod shape;
mod solid;
mod surface_tree;
mod texture;
mod transform;
mod trigonometry;
mod unroll;
mod vector;

pub use boolean::{BooleanBackend, BooleanError, Cancellation, ManifoldBackend};
pub use build::{BuildError, BuildLimits, build_solid, build_solid_within};
pub use contour::{Contour, ContourError};
pub use hollow::{Hollow, Opening};
pub use maix::{DecodeError, EncodeError, decode_maix, encode_maix};
pub use mesh::{Mesh, Vertex};
pub use recipe::{RecipeError, describe_json_error, parse_shape, read_shape};
pub use repeat::reflect;
pub use shading::shaded_mesh;
pub use shape::{Axis, ExtrudeProfile, Geometry, Shape};
pub use solid::{Bounds, Solid, cuboid};
pub use surface_tree::{Gap, SearchStopped, SurfaceTree};
pub use transform::{Matrix, Transform, rotate, rotation_degrees, rotation_matrix, transpose};
