use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::replace::{remove_leftovers, replace_file};

const MAX_RECENT: usize = 5;

/// A project that was open before.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RecentFile {
    pub name: String,
    pub path: String,
}

/// The last projects, the newest first, in a file of the app.
pub struct RecentFiles {
    list: PathBuf,
    paths: Vec<String>,
}

impl RecentFiles {
    /// Reads the list. Without one that can be read, it starts empty.
    pub fn load(list: PathBuf) -> Self {
        let paths = read_list(&list).unwrap_or_default();
        Self { list, paths }
    }

    /// Puts a project first.
    pub fn add(&mut self, path: &Path) -> io::Result<()> {
        // JSON cannot hold a path that is not Unicode, and it can still be opened by hand.
        let Some(path) = path.to_str() else {
            return Ok(());
        };
        // Another window of the app may have written it.
        if let Ok(paths) = read_list(&self.list) {
            self.paths = paths;
        }
        self.paths.retain(|other| other != path);
        self.paths.insert(0, path.to_owned());
        self.paths.truncate(MAX_RECENT);
        if let Some(folder) = self.list.parent() {
            fs::create_dir_all(folder)?;
        }
        replace_file(&self.list, &serde_json::to_vec(&self.paths)?)?;
        remove_leftovers(&self.list)
    }

    /// Lists the projects as the menu shows them.
    pub fn files(&self) -> Vec<RecentFile> {
        let describe = |path: &String| RecentFile {
            name: name_of(Path::new(path)),
            path: path.clone(),
        };
        self.paths.iter().map(describe).collect()
    }
}

/// The name of a project, which is the one of its file without the extension.
pub fn name_of(path: &Path) -> String {
    let name = path.file_stem().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

fn read_list(list: &Path) -> io::Result<Vec<String>> {
    match fs::read(list) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        bytes => Ok(serde_json::from_slice(&bytes?)?),
    }
}
