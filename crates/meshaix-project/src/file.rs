use std::fs::File;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{ErrorKind, Read};
use std::path::Path;

use meshaix_scene::SavedModel;
use serde::{Deserialize, Serialize};

use crate::replace::replace_file;
use crate::{ProjectError, format};

/// The biggest file to open, in bytes. It will have to grow with the textures.
const MAX_FILE: u64 = 64 * 1024 * 1024;

/// Identifies the content of a file, to notice if another program changes it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stamp(u64);

impl Stamp {
    fn of(bytes: &[u8]) -> Self {
        let mut hasher = DefaultHasher::new();
        bytes.hash(&mut hasher);
        Self(hasher.finish())
    }
}

/// Writes a project. If it fails or the power goes out, the file that was there stays whole.
///
/// With `expected`, it fails if the file is gone or is not the one of that stamp.
pub fn save_project(
    saved: &SavedModel,
    path: &Path,
    expected: Option<Stamp>,
) -> Result<Stamp, ProjectError> {
    let bytes = format::encode(saved)?;
    if format::decode(&bytes)? != *saved {
        return Err(ProjectError::Invalid(
            "the model has numbers that cannot be stored".to_owned(),
        ));
    }
    if let Some(expected) = expected {
        check_unchanged(path, expected)?;
    }
    replace_file(path, &bytes).map_err(ProjectError::Write)?;
    Ok(Stamp::of(&bytes))
}

/// Reads a project, without building its shapes.
pub fn read_project(path: &Path) -> Result<(SavedModel, Stamp), ProjectError> {
    let bytes = read_file(path)?;
    Ok((format::decode(&bytes)?, Stamp::of(&bytes)))
}

/// Fails if the file is gone or its content is not the one of the stamp.
pub fn check_unchanged(path: &Path, expected: Stamp) -> Result<(), ProjectError> {
    match read_file(path) {
        Ok(bytes) if Stamp::of(&bytes) == expected => Ok(()),
        Err(ProjectError::Read(error)) if error.kind() == ErrorKind::NotFound => {
            Err(ProjectError::Missing)
        }
        Err(ProjectError::Read(error)) => Err(ProjectError::Read(error)),
        _ => Err(ProjectError::Changed),
    }
}

fn read_file(path: &Path) -> Result<Vec<u8>, ProjectError> {
    // Opening something like a pipe would wait forever.
    if !path.metadata().map_err(ProjectError::Read)?.is_file() {
        return Err(ProjectError::NotAProject);
    }
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(MAX_FILE + 1).read_to_end(&mut bytes))
        .map_err(ProjectError::Read)?;
    if bytes.len() as u64 > MAX_FILE {
        return Err(ProjectError::TooLarge(format!(
            "the file has more than {} MB",
            MAX_FILE / 1024 / 1024
        )));
    }
    Ok(bytes)
}
