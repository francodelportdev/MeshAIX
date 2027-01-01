//! The `.meshaix` file: a ZIP with everything needed to get the same model back.

mod archive;
mod error;
mod format;
mod replace;

use std::fs::File;
use std::io::Read;
use std::path::Path;

use meshaix_geometry::Cancellation;
use meshaix_scene::Scene;

pub use error::ProjectError;
pub use format::VERSION;

/// The biggest file to open, in bytes. It will have to grow with the textures.
const MAX_FILE: u64 = 64 * 1024 * 1024;

/// Writes a project. If it fails or the power goes out, the file that was there stays whole.
pub fn save_project(scene: &Scene, path: &Path) -> Result<(), ProjectError> {
    let saved = scene.to_saved()?;
    let bytes = format::encode(&saved)?;
    if format::decode(&bytes)? != saved {
        return Err(ProjectError::Invalid(
            "the model has numbers that cannot be stored".to_owned(),
        ));
    }
    replace::replace_file(path, &bytes).map_err(ProjectError::Write)
}

/// Reads a project as a new model. Another thread can cancel it.
pub fn open_project(path: &Path, cancellation: &Cancellation) -> Result<Scene, ProjectError> {
    let bytes = read_file(path)?;
    let saved = format::decode(&bytes)?;
    Ok(Scene::from_saved(&saved, cancellation)?)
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
