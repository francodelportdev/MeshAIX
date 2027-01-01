use meshaix_scene::{SavedModel, SavedPart, SavedShape};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::ProjectError;
use crate::archive::{Archive, pack};

/// The format that this app writes. Anything new in a project needs another number.
pub const VERSION: u64 = 1;

const PROJECT: &str = "project.json";
const MODEL: &str = "model.json";

/// The only field that every version has.
#[derive(Deserialize)]
struct Header {
    version: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectFile {
    version: u64,
    parts: Vec<SavedPart>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ModelFile {
    parts: Vec<SavedShape>,
}

/// Writes the bytes of a project.
pub fn encode(saved: &SavedModel) -> Result<Vec<u8>, ProjectError> {
    let project = ProjectFile {
        version: VERSION,
        parts: saved.parts.clone(),
    };
    let model = ModelFile {
        parts: saved.shapes.clone(),
    };
    pack(&[
        (PROJECT, write_json(&project)?),
        (MODEL, write_json(&model)?),
    ])
}

/// Reads the bytes of a project, without building its shapes.
pub fn decode(bytes: &[u8]) -> Result<SavedModel, ProjectError> {
    let mut archive = Archive::open(bytes)?;
    let project = archive.read(PROJECT)?;
    // Before anything else, because a newer version may have other files and fields.
    let Header { version } = read_json(PROJECT, &project)?;
    if version > VERSION {
        return Err(ProjectError::NewerVersion {
            found: version,
            supported: VERSION,
        });
    }
    if version == 0 {
        return Err(ProjectError::Invalid("there is no version 0".to_owned()));
    }
    archive.check_names(&[PROJECT, MODEL])?;
    let ProjectFile { parts, .. } = read_json(PROJECT, &project)?;
    let ModelFile { parts: shapes } = read_json(MODEL, &archive.read(MODEL)?)?;
    Ok(SavedModel { parts, shapes })
}

fn write_json(value: &impl Serialize) -> Result<Vec<u8>, ProjectError> {
    serde_json::to_vec(value).map_err(|error| ProjectError::Write(error.into()))
}

fn read_json<T: DeserializeOwned>(name: &str, bytes: &[u8]) -> Result<T, ProjectError> {
    serde_json::from_slice(bytes).map_err(|error| ProjectError::Invalid(format!("{name}: {error}")))
}
