use meshaix_project::{FileErrorCode, ProjectError};
use meshaix_scene::{ErrorCode, SceneError};
use serde::Serialize;

/// Why a request failed. The interface explains the code, and shows the detail folded.
#[derive(Clone, Serialize)]
pub struct Failure {
    code: Code,
    detail: String,
}

#[derive(Clone, Serialize)]
#[serde(untagged)]
enum Code {
    Scene(ErrorCode),
    File(FileErrorCode),
}

impl Failure {
    /// For a part of the app that is not running anymore.
    pub fn stopped(part: &str) -> Self {
        Self {
            code: Code::Scene(ErrorCode::EngineStopped),
            detail: format!("{part} stopped. Restart the app"),
        }
    }

    /// For something to open that is not there.
    pub fn not_found(problem: &str) -> Self {
        Self {
            code: Code::File(FileErrorCode::MissingFile),
            detail: problem.to_owned(),
        }
    }
}

impl From<SceneError> for Failure {
    fn from(error: SceneError) -> Self {
        Self {
            code: Code::Scene(error.code),
            detail: error.to_string(),
        }
    }
}

impl From<ProjectError> for Failure {
    fn from(error: ProjectError) -> Self {
        Self {
            code: Code::File(error.code()),
            detail: error.to_string(),
        }
    }
}
