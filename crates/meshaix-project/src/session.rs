use std::io;
use std::path::{Path, PathBuf};

use meshaix_scene::SavedModel;
use serde::Serialize;

use crate::draft::{About, Draft, DraftSummary, take_abandoned};
use crate::file::{Stamp, check_unchanged, read_project, save_project};
use crate::recent::{RecentFile, RecentFiles, name_of};
use crate::replace::remove_leftovers;
use crate::{FileErrorCode, ProjectError};

/// Keeps the changes of the open project in its file, or in a draft while there is none.
pub struct Session {
    drafts: PathBuf,
    recent: RecentFiles,
    /// The drafts of apps that closed without warning, the newest last.
    abandoned: Vec<Draft>,
    /// The ones that did not open. They stay on the disk, and in use, so nothing deletes them.
    set_aside: Vec<Draft>,
    project: Project,
}

#[derive(Default)]
struct Project {
    source: Source,
    current: SavedModel,
    /// What closing would leave: the model in the file, or the one that was opened without any.
    kept: Option<SavedModel>,
    problem: Option<Problem>,
}

/// Where a project comes from, and where its changes go.
#[derive(Default)]
pub struct Source {
    name: Option<String>,
    file: Option<ProjectFile>,
    draft: Option<Draft>,
}

struct ProjectFile {
    path: PathBuf,
    /// What the app last read or wrote in it. Without it, the file is never overwritten.
    stamp: Option<Stamp>,
}

/// Why the last changes are not in the file.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Problem {
    pub code: FileErrorCode,
    /// The technical message, in English.
    pub detail: String,
}

/// Whether the changes of the project are safe.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kept {
    /// There is no file, and nothing that is worth one.
    Untouched,
    /// There is no file yet. The changes are in a draft.
    Draft,
    Saving,
    Saved,
    Failed,
}

/// What the interface shows about the open project.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Status {
    /// Nothing in a new project.
    pub name: Option<String>,
    pub has_file: bool,
    pub kept: Kept,
    pub problem: Option<Problem>,
    pub recent: Vec<RecentFile>,
}

impl Source {
    /// A model that has no file, such as an example.
    pub fn named(name: Option<String>) -> Self {
        Self {
            name,
            ..Self::default()
        }
    }

    /// Fails if the file does not have what the app last read or wrote in it.
    fn check_file(&self) -> Result<(), ProjectError> {
        let Some(file) = &self.file else {
            return Ok(());
        };
        let stamp = file.stamp.ok_or(ProjectError::Changed)?;
        check_unchanged(&file.path, stamp)
    }
}

impl Session {
    /// Starts with an empty project. `folder` is the one of the app, for the drafts and the list.
    pub fn new(folder: &Path) -> Self {
        Self {
            recent: RecentFiles::load(folder.join("recent.json")),
            abandoned: Vec::new(),
            set_aside: Vec::new(),
            drafts: folder.join("drafts"),
            project: Project {
                kept: Some(SavedModel::default()),
                ..Project::default()
            },
        }
    }

    /// Looks for the drafts of apps that closed without warning. Gives the problems of the others.
    pub fn find_abandoned(&mut self) -> Vec<io::Error> {
        let found = take_abandoned(&self.drafts);
        self.abandoned = found.drafts;
        found.problems
    }

    /// Reads a project to open it.
    pub fn read(path: &Path) -> Result<(SavedModel, Source), ProjectError> {
        let (saved, stamp) = read_project(path)?;
        let source = Source {
            name: Some(name_of(path)),
            file: Some(ProjectFile {
                path: path.to_owned(),
                stamp: Some(stamp),
            }),
            draft: None,
        };
        Ok((saved, source))
    }

    /// Describes the newest draft to recover, if there is one.
    pub fn abandoned_draft(&self) -> io::Result<Option<DraftSummary>> {
        self.abandoned.last().map(Draft::summary).transpose()
    }

    /// Reads the newest draft to open it. It stays until its changes are safe.
    ///
    /// If it cannot be read, the next one is offered.
    pub fn recover(&mut self) -> Result<Option<(SavedModel, Source)>, ProjectError> {
        let Some(draft) = self.abandoned.pop() else {
            return Ok(None);
        };
        let (saved, about) = match draft.read() {
            Ok(content) => content,
            Err(error) => {
                self.set_aside.push(draft);
                return Err(error);
            }
        };
        let file = about.path.map(|path| ProjectFile {
            path: path.into(),
            stamp: about.stamp,
        });
        let source = Source {
            name: about.name,
            file,
            draft: Some(draft),
        };
        Ok(Some((saved, source)))
    }

    /// Takes back a draft that was not opened in the end, so it can be offered again.
    pub fn give_back(&mut self, source: Source) {
        self.abandoned.extend(source.draft);
    }

    /// Takes back a draft that does not open, and offers the next one until the app starts again.
    pub fn set_aside(&mut self, source: Source) {
        self.set_aside.extend(source.draft);
    }

    /// Deletes the newest draft to recover.
    pub fn discard_abandoned(&mut self) -> io::Result<()> {
        self.abandoned.pop().map_or(Ok(()), Draft::remove)
    }

    /// Forgets the project that was open, with its draft, and follows another one.
    pub fn open(&mut self, source: Source, saved: SavedModel) -> io::Result<()> {
        let removed = self.end();
        // What was in a draft is not in any file yet.
        let kept = source.draft.is_none().then(|| saved.clone());
        let path = source.file.as_ref().map(|file| file.path.clone());
        self.project = Project {
            source,
            current: saved,
            kept,
            problem: None,
        };
        let listed = path.map_or(Ok(()), |path| self.remember(&path));
        removed.and(listed)
    }

    /// Follows a change of the model. Nothing is written until `store`.
    pub fn change(&mut self, saved: SavedModel) {
        self.project.current = saved;
    }

    /// Writes the changes that are not safe yet. What went wrong is in the status.
    ///
    /// The error is only about cleaning: a draft that is not needed anymore and is still there.
    pub fn store(&mut self) -> io::Result<()> {
        if !self.project.is_kept() {
            return self.write();
        }
        self.project.problem = None;
        self.remove_draft()
    }

    /// Writes the file even without changes, so it is there again if it was deleted.
    ///
    /// With `replaces`, also over what another program wrote in it.
    pub fn save(&mut self, replaces: bool) -> io::Result<()> {
        if let Some(file) = self.project.source.file.as_ref().filter(|_| replaces) {
            let path = file.path.clone();
            return match save_project(&self.project.current, &path, None) {
                Ok(stamp) => self.finish_saving(path, stamp),
                Err(error) => self.fail(&error),
            };
        }
        self.write()
    }

    /// Saves the project in another file, and follows that one from now on.
    ///
    /// If it fails, the project stays as it was.
    pub fn save_as(&mut self, path: &Path) -> Result<io::Result<()>, ProjectError> {
        let stamp = save_project(&self.project.current, path, None)?;
        self.project.source.name = Some(name_of(path));
        let cleaned = self.finish_saving(path.to_owned(), stamp);
        Ok(cleaned.and(self.remember(path)))
    }

    /// Tells whether closing the project now would lose something, after trying to store it.
    ///
    /// The error is only about cleaning, as in `store`.
    pub fn would_lose(&mut self) -> (bool, io::Result<()>) {
        let stored = self.store();
        if !self.project.is_kept() {
            return (true, stored);
        }
        let Err(error) = self.project.source.check_file() else {
            return (false, stored);
        };
        // The model on screen may be the only one left.
        let drafted = self.fail(&error);
        (true, stored.and(drafted))
    }

    /// Deletes the draft of the open project, because the user does not want it.
    pub fn end(&mut self) -> io::Result<()> {
        self.project.kept = Some(self.project.current.clone());
        self.remove_draft()
    }

    /// The file of the project, if it has one.
    pub fn path(&self) -> Option<&Path> {
        Some(&self.project.source.file.as_ref()?.path)
    }

    /// Tells whether a path is one of the last projects.
    pub fn is_recent(&self, path: &str) -> bool {
        self.recent.files().iter().any(|file| file.path == path)
    }

    /// Describes the project and whether its changes are safe.
    pub fn status(&self) -> Status {
        let Project {
            source, problem, ..
        } = &self.project;
        let has_file = source.file.is_some();
        let kept = match (problem, self.project.is_kept()) {
            (Some(_), _) => Kept::Failed,
            (None, true) if has_file => Kept::Saved,
            (None, true) => Kept::Untouched,
            (None, false) if has_file => Kept::Saving,
            (None, false) => Kept::Draft,
        };
        Status {
            name: source.name.clone(),
            has_file,
            kept,
            problem: problem.clone(),
            recent: self.recent.files(),
        }
    }

    /// Lists the file of the project, and cleans its folder.
    fn remember(&mut self, path: &Path) -> io::Result<()> {
        let listed = self.recent.add(path);
        listed.and(remove_leftovers(path))
    }

    fn write(&mut self) -> io::Result<()> {
        let Some(file) = &self.project.source.file else {
            self.project.problem = self.write_draft().err().as_ref().map(Problem::from);
            return Ok(());
        };
        let path = file.path.clone();
        let saving = match file.stamp {
            Some(stamp) => save_project(&self.project.current, &path, Some(stamp)),
            None => Err(ProjectError::Changed),
        };
        match saving {
            Ok(stamp) => self.finish_saving(path, stamp),
            Err(error) => self.fail(&error),
        }
    }

    fn finish_saving(&mut self, path: PathBuf, stamp: Stamp) -> io::Result<()> {
        let project = &mut self.project;
        project.source.file = Some(ProjectFile {
            path,
            stamp: Some(stamp),
        });
        project.kept = Some(project.current.clone());
        project.problem = None;
        self.remove_draft()
    }

    /// Without its file, the changes go to a draft, to survive if the app closes.
    fn fail(&mut self, error: &ProjectError) -> io::Result<()> {
        // What is in the file is not known anymore, or is not this model.
        self.project.kept = None;
        let mut problem = Problem::from(error);
        if let Err(error) = self.write_draft() {
            problem.detail = format!("{}. There is no draft either: {error}", problem.detail);
        }
        self.project.problem = Some(problem);
        Ok(())
    }

    fn write_draft(&mut self) -> Result<(), ProjectError> {
        let source = &mut self.project.source;
        let draft = match source.draft.take() {
            Some(draft) => draft,
            None => {
                let file = source.file.as_ref();
                let about = About {
                    name: source.name.clone(),
                    path: file.and_then(|file| file.path.to_str()).map(str::to_owned),
                    stamp: file.and_then(|file| file.stamp),
                };
                Draft::create(&self.drafts, &about)?
            }
        };
        let written = draft.write(&self.project.current);
        source.draft = Some(draft);
        written
    }

    fn remove_draft(&mut self) -> io::Result<()> {
        let draft = self.project.source.draft.take();
        draft.map_or(Ok(()), Draft::remove)
    }
}

impl Project {
    fn is_kept(&self) -> bool {
        self.kept.as_ref() == Some(&self.current)
    }
}

impl From<&ProjectError> for Problem {
    fn from(error: &ProjectError) -> Self {
        Self {
            code: error.code(),
            detail: error.to_string(),
        }
    }
}
