//! Parts of a model, their names and their IDs, independent of the app shell and the interface.

mod alias;
mod checks;
mod form;
mod id;
mod layout;
mod names;
mod numbers;
mod place;
mod pose;
mod queue;
mod request;
mod scene;
mod suggestion;
mod transform;

pub use checks::{Warning, WarningKind};
pub use form::{CopyOf, Mirror};
pub use names::PartNames;
pub use place::{Align, Base, Place};
pub use pose::{Frame, Pose};
pub use queue::SceneQueue;
pub use request::SceneError;
pub use scene::{Adjustment, ChangedParts, Extent, Follower, Limits, Part, PartSummary, Scene};
