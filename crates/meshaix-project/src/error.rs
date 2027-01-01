use std::error::Error;
use std::fmt;
use std::io::{self, ErrorKind};

use serde::Serialize;

/// The kind of a `ProjectError`, for the interface to explain it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FileErrorCode {
    NotAProject,
    NewerVersion,
    DamagedFile,
    InvalidProject,
    TooLargeFile,
    MissingFile,
    ChangedFile,
    MissingFolder,
    NoPermission,
    DiskFull,
    NotRead,
    NotWritten,
}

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
    /// It was there before, and now it is not.
    Missing,
    /// Another program wrote it after this one.
    Changed,
    Read(io::Error),
    Write(io::Error),
}

impl ProjectError {
    /// Tells what kind of problem it is.
    pub fn code(&self) -> FileErrorCode {
        match self {
            Self::NotAProject => FileErrorCode::NotAProject,
            Self::NewerVersion { .. } => FileErrorCode::NewerVersion,
            Self::Damaged(_) => FileErrorCode::DamagedFile,
            Self::Invalid(_) => FileErrorCode::InvalidProject,
            Self::TooLarge(_) => FileErrorCode::TooLargeFile,
            Self::Missing => FileErrorCode::MissingFile,
            Self::Changed => FileErrorCode::ChangedFile,
            Self::Read(error) => match error.kind() {
                ErrorKind::NotFound => FileErrorCode::MissingFile,
                ErrorKind::PermissionDenied => FileErrorCode::NoPermission,
                _ => FileErrorCode::NotRead,
            },
            Self::Write(error) => match error.kind() {
                ErrorKind::NotFound => FileErrorCode::MissingFolder,
                ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => {
                    FileErrorCode::NoPermission
                }
                ErrorKind::StorageFull | ErrorKind::QuotaExceeded => FileErrorCode::DiskFull,
                _ => FileErrorCode::NotWritten,
            },
        }
    }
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
            Self::Missing => write!(f, "the file is not there anymore"),
            Self::Changed => write!(f, "another program changed the file"),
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
