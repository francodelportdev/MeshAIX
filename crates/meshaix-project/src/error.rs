use std::error::Error;
use std::fmt;
use std::io;

use meshaix_scene::RestoreError;

/// Why a project could not be opened or saved.
#[derive(Debug)]
pub enum ProjectError {
    /// The file is something else.
    NotAProject,
    /// Made by a newer app, with things this one does not know.
    NewerVersion {
        found: u64,
        supported: u64,
    },
    /// Cut short, or with bytes that changed.
    Damaged(String),
    /// Whole, but it describes something that a project cannot have.
    Invalid(String),
    TooLarge(String),
    Cancelled,
    Read(io::Error),
    Write(io::Error),
}

impl fmt::Display for ProjectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAProject => write!(f, "the file is not a MeshAIX project"),
            Self::NewerVersion { found, supported } => write!(
                f,
                "the project was saved by a newer version of MeshAIX: its format is {found}, \
                 and this app opens up to {supported}. Update MeshAIX to open it"
            ),
            Self::Damaged(problem) => write!(f, "the file is damaged: {problem}"),
            Self::Invalid(problem) => write!(f, "the project is not valid: {problem}"),
            Self::TooLarge(problem) => write!(f, "the project is too large: {problem}"),
            Self::Cancelled => write!(f, "it was cancelled"),
            Self::Read(error) => write!(f, "could not read the file: {error}"),
            Self::Write(error) => write!(f, "could not write the file: {error}"),
        }
    }
}

impl Error for ProjectError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Read(error) | Self::Write(error) => Some(error),
            _ => None,
        }
    }
}

impl From<RestoreError> for ProjectError {
    fn from(error: RestoreError) -> Self {
        match error {
            RestoreError::Invalid(problem) => Self::Invalid(problem),
            RestoreError::TooLarge(problem) => Self::TooLarge(problem),
            RestoreError::Cancelled => Self::Cancelled,
        }
    }
}
