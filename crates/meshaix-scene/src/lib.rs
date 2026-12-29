//! Parts of a model, their names and their IDs, independent of the app shell and the interface.

mod alias;
mod id;
mod queue;
mod request;
mod scene;

pub use queue::SceneQueue;
pub use request::SceneError;
pub use scene::{Part, PartSummary, Scene, SetPartsResponse};
