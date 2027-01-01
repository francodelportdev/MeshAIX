use std::fs::{self, File, TryLockError};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use meshaix_scene::SavedModel;
use serde::{Deserialize, Serialize};

use crate::file::{Stamp, read_project, save_project};
use crate::{ProjectError, replace};

const LOCK: &str = "lock";
const ABOUT: &str = "about.json";
const MODEL: &str = "draft.meshaix";

/// The project that a draft belongs to.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct About {
    pub name: Option<String>,
    /// Where it was saved before, if it was.
    pub path: Option<String>,
    pub stamp: Option<Stamp>,
}

/// A draft that an app left when it closed without warning.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DraftSummary {
    pub name: Option<String>,
    /// In milliseconds since 1970.
    pub saved_at: u64,
}

/// A folder of the app with changes that are not in any file of the user.
///
/// The lock tells whether the app that wrote it is still running. The system frees it if it dies.
pub struct Draft {
    folder: PathBuf,
    lock: File,
}

impl Draft {
    /// Creates a draft without a model yet.
    pub fn create(drafts: &Path, about: &About) -> Result<Self, ProjectError> {
        let create = || {
            let folder = drafts.join(replace::random_name()?);
            fs::create_dir_all(&folder)?;
            let lock = File::create_new(folder.join(LOCK))?;
            lock.try_lock()?;
            fs::write(folder.join(ABOUT), serde_json::to_vec(about)?)?;
            Ok(Self { folder, lock })
        };
        create().map_err(ProjectError::Write)
    }

    /// Replaces the model of the draft.
    pub fn write(&self, saved: &SavedModel) -> Result<(), ProjectError> {
        save_project(saved, &self.folder.join(MODEL), None)?;
        Ok(())
    }

    /// Reads the model and the project it belongs to.
    pub fn read(&self) -> Result<(SavedModel, About), ProjectError> {
        let (saved, _) = read_project(&self.folder.join(MODEL))?;
        Ok((saved, self.about()))
    }

    /// Describes the draft to offer it.
    pub fn summary(&self) -> io::Result<DraftSummary> {
        let time = self.modified()?.duration_since(UNIX_EPOCH);
        let milliseconds = time.map_or(0, |time| time.as_millis());
        Ok(DraftSummary {
            name: self.about().name,
            saved_at: u64::try_from(milliseconds).unwrap_or(u64::MAX),
        })
    }

    /// Deletes the draft.
    pub fn remove(self) -> io::Result<()> {
        // Windows does not delete a file that is open.
        drop(self.lock);
        fs::remove_dir_all(self.folder)
    }

    fn modified(&self) -> io::Result<SystemTime> {
        self.folder.join(MODEL).metadata()?.modified()
    }

    /// The model matters more than its name, so it can be recovered without it.
    fn about(&self) -> About {
        fs::read(self.folder.join(ABOUT))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }
}

/// The drafts that no running app is using, and what went wrong with the others.
#[derive(Default)]
pub struct AbandonedDrafts {
    /// The oldest first.
    pub drafts: Vec<Draft>,
    pub problems: Vec<io::Error>,
}

/// Takes the drafts that no running app is using, and deletes the empty ones.
///
/// A draft with a problem stays on the disk, and does not hide the others.
pub fn take_abandoned(drafts: &Path) -> AbandonedDrafts {
    let entries = match fs::read_dir(drafts) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return AbandonedDrafts::default(),
        Err(error) => {
            return AbandonedDrafts {
                problems: vec![describe(drafts, &error)],
                ..Default::default()
            };
        }
    };
    let mut found = Vec::new();
    let mut problems = Vec::new();
    for entry in entries {
        let taken = entry
            .map_err(|error| describe(drafts, &error))
            .and_then(|entry| take(entry.path()).map_err(|error| describe(&entry.path(), &error)));
        match taken {
            Ok(draft) => found.extend(draft),
            Err(problem) => problems.push(problem),
        }
    }
    found.sort_by_key(|(time, _)| *time);
    AbandonedDrafts {
        drafts: found.into_iter().map(|(_, draft)| draft).collect(),
        problems,
    }
}

/// Takes a draft with the time of its last change, or nothing if there is none to recover.
fn take(folder: PathBuf) -> io::Result<Option<(SystemTime, Draft)>> {
    let Ok(lock) = File::open(folder.join(LOCK)) else {
        // Not a draft, or one that is being created or deleted.
        return Ok(None);
    };
    match lock.try_lock() {
        Err(TryLockError::WouldBlock) => return Ok(None),
        Err(TryLockError::Error(error)) => return Err(error),
        Ok(()) => {}
    }
    let draft = Draft { folder, lock };
    match draft.modified() {
        Ok(time) => Ok(Some((time, draft))),
        // It died before writing a model.
        Err(error) if error.kind() == ErrorKind::NotFound => draft.remove().map(|()| None),
        Err(error) => Err(error),
    }
}

fn describe(path: &Path, error: &io::Error) -> io::Error {
    io::Error::new(error.kind(), format!("{}: {error}", path.display()))
}
