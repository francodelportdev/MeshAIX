//! Parts of a model, their names and their IDs, independent of the app shell and the interface.

mod alias;
mod checks;
mod edit;
mod form;
mod history;
mod id;
mod layout;
mod limits;
mod material;
mod names;
mod numbers;
mod place;
mod pose;
mod queue;
mod request;
mod saved;
mod scene;
mod suggestion;
mod transform;
mod work;

pub use checks::{Warning, WarningKind};
pub use edit::Edit;
pub use form::{CopyOf, Mirror};
pub use material::Material;
pub use names::PartNames;
pub use place::{Align, Base, Place};
pub use pose::{Frame, Pose};
pub use queue::{ChangeKind, Checkpoint, OpenRequest, Opening, Response, SceneQueue};
pub use request::{ErrorCode, SceneError};
pub use saved::{Progress, SavedModel, SavedPart, SavedShape, SavedTransform};
pub use scene::{
    Adjustment, ChangedParts, Extent, Follower, Limits, Part, PartChanges, PartPose, PartSummary,
    Scene,
};
pub use work::Work;
