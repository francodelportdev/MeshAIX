use std::fs::{self, OpenOptions, Permissions};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

/// Writes a file next to the old one and then takes its place, so there is always a whole one.
pub fn replace_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let (target, permissions) = find_target(path)?;
    let folder = match target.parent() {
        Some(parent) if parent != Path::new("") => parent,
        _ => Path::new("."),
    };
    // In the same folder, because a file cannot jump to another disk in one step.
    let temporary = folder.join(format!(".meshaix-{}.tmp", random_name()?));
    let result =
        write_whole(&temporary, bytes, permissions).and_then(|()| fs::rename(&temporary, &target));
    if let Err(error) = result {
        return Err(remove_after(&temporary, error));
    }
    sync_folder(folder)
}

/// Follows links, so the file they point at is the one that changes.
fn find_target(path: &Path) -> io::Result<(PathBuf, Option<Permissions>)> {
    let target = match fs::canonicalize(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok((path.to_owned(), None)),
        target => target?,
    };
    let details = fs::metadata(&target)?;
    if !details.is_file() {
        return Err(io::Error::new(ErrorKind::InvalidInput, "it is not a file"));
    }
    if details.permissions().readonly() {
        return Err(io::Error::new(
            ErrorKind::PermissionDenied,
            "the file is read-only",
        ));
    }
    Ok((target, Some(details.permissions())))
}

/// A name that no other file has.
pub fn random_name() -> io::Result<String> {
    let number = getrandom::u64().map_err(|error| io::Error::other(error.to_string()))?;
    Ok(format!("{number:016x}"))
}

fn write_whole(path: &Path, bytes: &[u8], permissions: Option<Permissions>) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(bytes)?;
    if let Some(permissions) = permissions {
        file.set_permissions(permissions)?;
    }
    // Without this, the new name could reach the disk before the bytes do.
    file.sync_all()
}

fn remove_after(temporary: &Path, error: io::Error) -> io::Error {
    match fs::remove_file(temporary) {
        Err(leftover) if leftover.kind() != ErrorKind::NotFound => io::Error::new(
            error.kind(),
            format!(
                "{error}. {} was left behind: {leftover}",
                temporary.display()
            ),
        ),
        _ => error,
    }
}

/// Makes sure that the new name is on the disk too.
#[cfg(unix)]
fn sync_folder(folder: &Path) -> io::Result<()> {
    match fs::File::open(folder)?.sync_all() {
        // Some network disks cannot do it, and the project is already whole.
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::InvalidInput | ErrorKind::Unsupported
            ) =>
        {
            Ok(())
        }
        result => result,
    }
}

#[cfg(not(unix))]
fn sync_folder(_folder: &Path) -> io::Result<()> {
    Ok(())
}
