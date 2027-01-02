use meshaix_agent::{ProviderError, Reason};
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
    Connection(ConnectionErrorCode),
    Provider(Reason),
    Chat(ChatErrorCode),
}

/// What can go wrong with the saved connections.
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionErrorCode {
    Incomplete,
    MissingConnection,
    /// It should be in the keychain, but it cannot be read.
    MissingKey,
    KeyNotDeleted,
    SettingsNotRead,
    SettingsNotWritten,
    CheckCancelled,
}

/// Why a request ended before the model finished, apart from a problem with the server.
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatErrorCode {
    StepLimit,
    FailureLimit,
    TokenLimit,
    /// The server stopped the answer.
    Interrupted,
}

impl Failure {
    /// For something that cannot be done until the agent ends.
    pub fn agent_working() -> Self {
        Self {
            code: Code::Scene(ErrorCode::AgentWorking),
            detail: "the agent is working".to_owned(),
        }
    }

    /// For a request that did not finish.
    pub fn chat(code: ChatErrorCode, detail: &str) -> Self {
        Self {
            code: Code::Chat(code),
            detail: detail.to_owned(),
        }
    }

    /// For a part of the app that is not running anymore.
    pub fn stopped(part: &str) -> Self {
        Self {
            code: Code::Scene(ErrorCode::EngineStopped),
            detail: format!("{part} stopped. Restart the app"),
        }
    }

    /// For a problem with the saved connections. The detail must not have a key.
    pub fn connection(code: ConnectionErrorCode, detail: &str) -> Self {
        Self {
            code: Code::Connection(code),
            detail: detail.to_owned(),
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

impl From<ProviderError> for Failure {
    fn from(error: ProviderError) -> Self {
        Self {
            code: Code::Provider(error.reason),
            detail: error.to_string(),
        }
    }
}
