//! The `.meshaix` file, a ZIP with everything needed to get the same model back, and where it is kept.

mod archive;
mod draft;
mod error;
mod file;
mod format;
mod recent;
mod replace;
mod session;

pub use draft::DraftSummary;
pub use error::{FileErrorCode, ProjectError};
pub use file::{Stamp, read_project, save_project};
pub use format::VERSION;
pub use recent::RecentFile;
pub use replace::{random_name, remove_leftovers, replace_file};
pub use session::{Kept, Problem, Session, Source, Status};
