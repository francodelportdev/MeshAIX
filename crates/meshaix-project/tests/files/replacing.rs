use std::fs;
#[cfg(unix)]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(unix)]
use std::thread;

use crate::common::{Folder, assert_same, open, save, scene_of};
use meshaix_project::{ProjectError, save_project};

const CHEST: &str = include_str!("../../../../examples/chest.json");
const TREASURE: &str = include_str!("../../../../examples/treasure-chest.json");

#[test]
fn replaces_a_project_and_leaves_nothing_else() {
    let folder = Folder::new();
    let path = folder.file("project.meshaix");
    save(&scene_of(CHEST), &path);
    let treasure = scene_of(TREASURE);
    save(&treasure, &path);
    assert_same(&open(&path).expect("a project"), &treasure, "replaced");
    assert_eq!(folder.names(), ["project.meshaix"]);
}

#[test]
fn leaves_the_folder_as_it_was_when_it_cannot_save() {
    let folder = Folder::new();
    let scene = scene_of(CHEST);
    let taken = folder.file("folder.meshaix");
    fs::create_dir(&taken).expect("folder");
    for path in [taken, folder.file("missing/project.meshaix")] {
        let error = save_project(&scene.to_saved(), &path, None).expect_err("no place to save");
        assert!(matches!(error, ProjectError::Write(_)), "{error:?}");
        assert_eq!(folder.names(), ["folder.meshaix"]);
    }
}

#[test]
fn does_not_replace_a_read_only_project() {
    let folder = Folder::new();
    let path = folder.file("project.meshaix");
    let chest = scene_of(CHEST);
    save(&chest, &path);
    let original = fs::metadata(&path).expect("details").permissions();
    let mut locked = original.clone();
    locked.set_readonly(true);
    fs::set_permissions(&path, locked).expect("lock");
    let error = save_project(&scene_of(TREASURE).to_saved(), &path, None).expect_err("read-only");
    assert!(error.to_string().contains("read-only"), "{error}");
    fs::set_permissions(&path, original).expect("unlock");
    assert_same(&open(&path).expect("a project"), &chest, "read-only");
}

#[cfg(unix)]
#[test]
fn keeps_the_link_and_the_permissions_of_the_file() {
    use std::os::unix::fs::{PermissionsExt, symlink};

    let folder = Folder::new();
    let (path, link) = (folder.file("real.meshaix"), folder.file("link.meshaix"));
    save(&scene_of(CHEST), &path);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).expect("permissions");
    symlink(&path, &link).expect("link");
    let treasure = scene_of(TREASURE);
    save(&treasure, &link);
    assert!(fs::symlink_metadata(&link).expect("link").is_symlink());
    assert_same(&open(&path).expect("a project"), &treasure, "link");
    let mode = fs::metadata(&path).expect("details").permissions().mode();
    assert_eq!(mode & 0o777, 0o640);
}

/// What another program reads at any moment is what would be left if the app stopped there.
#[cfg(unix)]
#[test]
fn has_a_whole_project_at_every_moment_of_a_save() {
    let folder = Folder::new();
    let path = folder.file("project.meshaix");
    let scenes = [scene_of(CHEST), scene_of(TREASURE)];
    let versions = scenes.each_ref().map(|scene| {
        save(scene, &path);
        fs::read(&path).expect("file")
    });
    let is_saving = AtomicBool::new(true);
    let mut times_found = [0, 0];
    thread::scope(|threads| {
        threads.spawn(|| {
            for scene in scenes.iter().cycle().take(400) {
                save(scene, &path);
            }
            is_saving.store(false, Ordering::Relaxed);
        });
        while is_saving.load(Ordering::Relaxed) {
            let bytes = fs::read(&path).expect("file");
            let found = versions.iter().position(|version| *version == bytes);
            times_found[found.expect("half a project")] += 1;
        }
    });
    assert!(
        times_found.iter().all(|&times| times > 0),
        "{times_found:?}"
    );
}
