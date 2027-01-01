use std::io::{Cursor, Read, Write};

use zip::read::{ArchiveOffset, Config};
use zip::result::ZipError;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::ProjectError;

/// The biggest text inside a project, in bytes. A small ZIP can grow to fill the memory.
const MAX_ENTRY: u64 = 16 * 1024 * 1024;
/// How every ZIP with something inside starts.
const SIGNATURE: &[u8] = b"PK\x03\x04";

/// The files inside a project. They are only read in memory, never extracted to the disk.
pub struct Archive<'a>(ZipArchive<Cursor<&'a [u8]>>);

impl<'a> Archive<'a> {
    /// Finds the files inside, without reading them yet.
    pub fn open(bytes: &'a [u8]) -> Result<Self, ProjectError> {
        if !bytes.starts_with(SIGNATURE) {
            return Err(ProjectError::NotAProject);
        }
        let config = Config {
            archive_offset: ArchiveOffset::Known(0),
        };
        let archive = ZipArchive::with_config(config, Cursor::new(bytes)).map_err(damaged)?;
        if archive.has_duplicate_names() {
            return Err(ProjectError::Invalid(
                "it has two files with the same name inside".to_owned(),
            ));
        }
        Ok(Self(archive))
    }

    /// Reads a file, up to a limit. The ZIP library compares its checksum.
    pub fn read(&mut self, name: &str) -> Result<Vec<u8>, ProjectError> {
        let entry = self.0.by_name(name).map_err(|error| match error {
            ZipError::FileNotFound => ProjectError::NotAProject,
            error => damaged(error),
        })?;
        let mut bytes = Vec::new();
        entry
            .take(MAX_ENTRY + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| ProjectError::Damaged(format!("{name}: {error}")))?;
        check_size(name, &bytes)?;
        Ok(bytes)
    }

    /// Rejects any file that is not in `known`, which saving would lose.
    pub fn check_names(&mut self, known: &[&str]) -> Result<(), ProjectError> {
        let is_known = |name: &[u8]| known.iter().any(|known| known.as_bytes() == name);
        if let Some(unknown) = self.0.file_names_raw().find(|name| !is_known(name)) {
            return Err(ProjectError::Invalid(format!(
                "it has a file that does not belong inside: {:?}",
                String::from_utf8_lossy(unknown)
            )));
        }
        // Other programs could read something else from a ZIP that contradicts itself.
        self.0.validate_header_consistency().map_err(damaged)?;
        if self.0.has_overlapping_files().map_err(damaged)? {
            return Err(ProjectError::Damaged("its files overlap".to_owned()));
        }
        Ok(())
    }
}

/// Packs some files. The same ones always give the same bytes, without dates.
pub fn pack(files: &[(&str, Vec<u8>)]) -> Result<Vec<u8>, ProjectError> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let unexpected = |error: ZipError| ProjectError::Write(error.into());
    for (name, bytes) in files {
        check_size(name, bytes)?;
        writer
            .start_file(*name, SimpleFileOptions::default())
            .map_err(unexpected)?;
        writer.write_all(bytes).map_err(ProjectError::Write)?;
    }
    Ok(writer.finish().map_err(unexpected)?.into_inner())
}

fn check_size(name: &str, bytes: &[u8]) -> Result<(), ProjectError> {
    if bytes.len() as u64 > MAX_ENTRY {
        let limit = MAX_ENTRY / 1024 / 1024;
        return Err(ProjectError::TooLarge(format!(
            "{name} has more than {limit} MB"
        )));
    }
    Ok(())
}

fn damaged(error: ZipError) -> ProjectError {
    ProjectError::Damaged(error.to_string())
}
