use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use meshaix_project::{FileErrorCode, Kept, Session, Source, read_project, save_project};
use meshaix_scene::SavedModel;

use crate::common::{Folder, save, scene_of};

/// A model with a box of that height.
fn model(height: u32) -> SavedModel {
    let request = format!(
        r#"{{ "parts": [{{ "name": "Box", "shape": {{ "op": "box", "size": [1, 1, {height}] }} }}] }}"#
    );
    let mut saved = scene_of(&request).to_saved();
    // Otherwise, two models with the same content would still be different.
    saved.parts[0].id = "part_00000001".to_owned();
    saved.shapes[0].id = "part_00000001".to_owned();
    saved
}

fn start(folder: &Folder) -> Session {
    let mut session = Session::new(&folder.file("app"));
    assert!(session.find_abandoned().is_empty());
    session
}

/// Opens an example, which has no file.
fn open_example(session: &mut Session) {
    let source = Source::named(Some("Chest".to_owned()));
    session.open(source, model(1)).expect("open");
}

fn open_file(session: &mut Session, path: &Path) {
    let (saved, source) = Session::read(path).expect("file");
    session.open(source, saved).expect("open");
}

fn change(session: &mut Session, height: u32) {
    session.change(model(height));
    session.store().expect("store");
}

fn saved_in(path: &Path) -> SavedModel {
    read_project(path).expect("file").0
}

fn drafts(folder: &Folder) -> usize {
    fs::read_dir(folder.file("app/drafts")).map_or(0, Iterator::count)
}

/// A session with a project of height 2 in a file.
fn with_file(folder: &Folder) -> Session {
    let mut session = start(folder);
    open_example(&mut session);
    change(&mut session, 2);
    session
        .save_as(&folder.file("boat.meshaix"))
        .expect("save")
        .expect("clean");
    session
}

fn would_lose(session: &mut Session) -> bool {
    let (is_lost, cleaned) = session.would_lose();
    cleaned.expect("clean");
    is_lost
}

fn problem(session: &Session) -> Option<FileErrorCode> {
    Some(session.status().problem?.code)
}

#[test]
fn keeps_changes_without_a_file_in_a_draft() {
    let folder = Folder::new();
    let mut session = start(&folder);
    open_example(&mut session);
    assert_eq!(session.status().kept, Kept::Untouched);
    assert!(!would_lose(&mut session));
    assert_eq!(drafts(&folder), 0);

    change(&mut session, 2);
    assert_eq!(session.status().kept, Kept::Draft);
    assert!(would_lose(&mut session));
    assert_eq!(drafts(&folder), 1);

    change(&mut session, 1);
    assert_eq!(session.status().kept, Kept::Untouched, "undone");
    assert_eq!(drafts(&folder), 0);
}

#[test]
fn saves_every_change_once_it_has_a_file() {
    let folder = Folder::new();
    let path = folder.file("boat.meshaix");
    let mut session = with_file(&folder);
    assert_eq!(drafts(&folder), 0);
    session.change(model(3));
    assert_eq!(session.status().kept, Kept::Saving);
    session.store().expect("store");
    let status = session.status();
    assert_eq!(
        (status.kept, status.name.as_deref()),
        (Kept::Saved, Some("boat"))
    );
    assert_eq!(saved_in(&path), model(3));
    assert!(!would_lose(&mut session));
}

#[test]
fn recovers_a_draft_after_a_crash() {
    let folder = Folder::new();
    let mut session = start(&folder);
    open_example(&mut session);
    change(&mut session, 2);
    let other = start(&folder);
    assert_eq!(
        other.abandoned_draft().expect("drafts"),
        None,
        "still in use"
    );
    drop((session, other));

    let mut session = start(&folder);
    let draft = session.abandoned_draft().expect("drafts").expect("draft");
    assert_eq!(draft.name.as_deref(), Some("Chest"));
    let (saved, source) = session.recover().expect("read").expect("draft");
    assert_eq!(saved, model(2));
    session.open(source, saved).expect("open");
    session.store().expect("store");
    assert_eq!(session.status().kept, Kept::Draft);
    assert_eq!(drafts(&folder), 1, "the same one");
    session.end().expect("end");
    assert_eq!(drafts(&folder), 0);
}

#[test]
fn recovers_into_its_file_the_changes_that_could_not_be_saved() {
    let folder = Folder::new();
    let path = folder.file("boat.meshaix");
    let mut session = with_file(&folder);
    let away = folder.file("away");
    fs::rename(&path, &away).expect("rename");
    change(&mut session, 3);
    assert_eq!(problem(&session), Some(FileErrorCode::MissingFile));
    assert!(!path.exists(), "it must ask first");
    drop(session);

    fs::rename(&away, &path).expect("rename");
    let mut session = start(&folder);
    let (saved, source) = session.recover().expect("read").expect("draft");
    session.open(source, saved).expect("open");
    session.store().expect("store");
    assert_eq!(session.status().kept, Kept::Saved);
    assert_eq!(saved_in(&path), model(3));
    assert_eq!(drafts(&folder), 0);
}

#[test]
fn offers_again_a_draft_that_did_not_open() {
    let folder = Folder::new();
    let mut session = start(&folder);
    open_example(&mut session);
    change(&mut session, 2);
    drop(session);

    let mut session = start(&folder);
    let (_, source) = session.recover().expect("read").expect("draft");
    session.give_back(source);
    assert!(session.abandoned_draft().expect("drafts").is_some());
    session.discard_abandoned().expect("discard");
    assert_eq!(session.abandoned_draft().expect("drafts"), None);
    assert_eq!(drafts(&folder), 0);
}

#[test]
fn does_not_overwrite_what_another_program_wrote() {
    let folder = Folder::new();
    let path = folder.file("boat.meshaix");
    let mut session = with_file(&folder);
    fs::write(&path, "from another program").expect("write");
    change(&mut session, 3);
    assert_eq!(problem(&session), Some(FileErrorCode::ChangedFile));
    assert_eq!(fs::read(&path).expect("file"), b"from another program");
    assert!(would_lose(&mut session));
    session.save(false).expect("save");
    assert_eq!(problem(&session), Some(FileErrorCode::ChangedFile));
    assert_eq!(drafts(&folder), 1);

    session.save(true).expect("save");
    assert_eq!(session.status().kept, Kept::Saved);
    assert_eq!(saved_in(&path), model(3));
    assert_eq!(drafts(&folder), 0);
}

#[test]
fn notices_a_deleted_file_before_closing() {
    let folder = Folder::new();
    let path = folder.file("boat.meshaix");
    let mut session = with_file(&folder);
    fs::remove_file(&path).expect("remove");
    assert!(would_lose(&mut session));
    assert_eq!(problem(&session), Some(FileErrorCode::MissingFile));
    session.save(true).expect("save");
    assert!(!would_lose(&mut session));
    assert_eq!(saved_in(&path), model(2));
}

#[test]
fn notices_before_closing_that_another_program_changed_the_file() {
    let folder = Folder::new();
    let path = folder.file("boat.meshaix");
    let mut session = with_file(&folder);
    save_project(&model(7), &path, None).expect("another program");
    assert!(would_lose(&mut session));
    assert_eq!(problem(&session), Some(FileErrorCode::ChangedFile));
    assert_eq!(saved_in(&path), model(7));
    assert_eq!(drafts(&folder), 1, "the model of the app is safe");
}

/// Leaves one draft for each height, the last one being the newest.
fn leave_drafts(folder: &Folder, heights: &[u32]) {
    let sessions: Vec<Session> = heights
        .iter()
        .map(|height| {
            let mut session = start(folder);
            open_example(&mut session);
            change(&mut session, *height);
            // Some systems give the same time to files written one after another.
            std::thread::sleep(Duration::from_millis(20));
            session
        })
        .collect();
    drop(sessions);
}

fn newest_draft(folder: &Folder) -> PathBuf {
    let entries = fs::read_dir(folder.file("app/drafts")).expect("drafts");
    let time = |folder: &PathBuf| {
        let model = folder.join("draft.meshaix").metadata();
        model.expect("model").modified().expect("time")
    };
    let folders = entries.map(|entry| entry.expect("entry").path());
    folders.max_by_key(time).expect("draft")
}

#[test]
fn a_damaged_draft_does_not_hide_the_others() {
    let folder = Folder::new();
    leave_drafts(&folder, &[2, 3]);
    let damaged = newest_draft(&folder).join("draft.meshaix");
    fs::write(&damaged, "damaged").expect("write");

    let mut session = start(&folder);
    assert!(session.recover().is_err());
    assert!(session.abandoned_draft().expect("drafts").is_some());
    let (saved, _source) = session.recover().expect("read").expect("draft");
    assert_eq!(saved, model(2));
    assert!(damaged.exists(), "only the user deletes it");
}

#[test]
fn a_draft_that_was_set_aside_is_offered_the_next_time() {
    let folder = Folder::new();
    leave_drafts(&folder, &[2, 3]);
    let mut session = start(&folder);
    let (saved, source) = session.recover().expect("read").expect("draft");
    assert_eq!(saved, model(3));
    session.set_aside(source);
    let (saved, source) = session.recover().expect("read").expect("draft");
    assert_eq!(saved, model(2));
    session.give_back(source);
    drop(session);

    let mut session = start(&folder);
    let (saved, _source) = session.recover().expect("read").expect("draft");
    assert_eq!(saved, model(3));
}

#[cfg(unix)]
#[test]
fn a_draft_that_cannot_be_looked_at_does_not_hide_the_others() {
    let folder = Folder::new();
    leave_drafts(&folder, &[2]);
    let broken = folder.file("app/drafts/broken");
    fs::create_dir(&broken).expect("folder");
    fs::write(broken.join("lock"), "").expect("lock");
    // A link to itself cannot be followed.
    std::os::unix::fs::symlink("draft.meshaix", broken.join("draft.meshaix")).expect("link");

    let mut session = Session::new(&folder.file("app"));
    let problems = session.find_abandoned();
    assert_eq!(problems.len(), 1);
    assert!(problems[0].to_string().contains("broken"), "{problems:?}");
    assert!(session.abandoned_draft().expect("drafts").is_some());
    assert!(broken.exists());
}

#[test]
fn stays_in_its_file_if_it_cannot_be_saved_in_another() {
    let folder = Folder::new();
    let mut session = with_file(&folder);
    let error = session
        .save_as(&folder.file("missing/boat.meshaix"))
        .expect_err("no folder");
    assert_eq!(error.code(), FileErrorCode::MissingFolder);
    assert_eq!(session.path(), Some(&*folder.file("boat.meshaix")));
    change(&mut session, 3);
    assert_eq!(session.status().kept, Kept::Saved);
}

#[test]
fn never_changes_the_first_file_after_saving_as() {
    let folder = Folder::new();
    let mut session = with_file(&folder);
    session
        .save_as(&folder.file("ship.meshaix"))
        .expect("save")
        .expect("clean");
    change(&mut session, 3);
    assert_eq!(saved_in(&folder.file("boat.meshaix")), model(2));
    assert_eq!(saved_in(&folder.file("ship.meshaix")), model(3));
    let recent = start(&folder).status().recent;
    let names: Vec<&str> = recent.iter().map(|file| &*file.name).collect();
    assert_eq!(names, ["ship", "boat"]);
}

#[test]
fn lists_only_the_last_projects_once() {
    let folder = Folder::new();
    let mut session = with_file(&folder);
    for name in ["a", "b", "c", "d", "e", "b"] {
        let path = folder.file(&format!("{name}.meshaix"));
        session.save_as(&path).expect("save").expect("clean");
    }
    open_file(&mut session, &folder.file("c.meshaix"));
    let names: Vec<String> = session
        .status()
        .recent
        .into_iter()
        .map(|file| file.name)
        .collect();
    assert_eq!(names, ["c", "b", "e", "d", "a"]);
}

#[cfg(unix)]
#[test]
fn keeps_a_draft_if_the_folder_does_not_let_it_save() {
    use std::os::unix::fs::PermissionsExt;

    let folder = Folder::new();
    let locked = folder.file("locked");
    fs::create_dir(&locked).expect("folder");
    let mut session = with_file(&folder);
    let path = locked.join("boat.meshaix");
    session.save_as(&path).expect("save").expect("clean");
    let allow = |mode| {
        fs::set_permissions(&locked, fs::Permissions::from_mode(mode)).expect("permissions");
    };
    allow(0o500);
    // The administrator can write anywhere, as in the containers of the CI.
    if fs::write(locked.join("probe"), "").is_err() {
        change(&mut session, 3);
        assert_eq!(problem(&session), Some(FileErrorCode::NoPermission));
        assert_eq!(saved_in(&path), model(2));
        assert_eq!(drafts(&folder), 1);
        allow(0o700);
        change(&mut session, 3);
        assert_eq!(session.status().kept, Kept::Saved);
        assert_eq!(drafts(&folder), 0);
    }
    allow(0o700);
}

#[test]
fn deletes_what_an_app_left_when_it_was_killed_while_saving() {
    let folder = Folder::new();
    let path = folder.file("work/boat.meshaix");
    fs::create_dir(folder.file("work")).expect("folder");
    save(
        &scene_of(
            r#"{ "parts": [{ "name": "Box", "shape": { "op": "box", "size": [1, 1, 1] } }] }"#,
        ),
        &path,
    );
    let old = SystemTime::now() - Duration::from_secs(2 * 60 * 60);
    let leave = |name: &str, time: SystemTime| {
        let file = File::create(folder.file(name)).expect("file");
        file.set_modified(time).expect("time");
    };
    fs::create_dir(folder.file("app")).expect("folder");
    let leave_all = || {
        leave("app/.meshaix-0123456789abcdef.tmp", old);
        leave("work/.meshaix-0123456789abcdef.tmp", old);
        leave("work/.meshaix-aaaaaaaaaaaaaaaa.tmp", SystemTime::now());
        leave("work/.meshaix-notes.tmp", old);
        leave("work/other.tmp", old);
    };
    let names = |name: &str| {
        let entries = fs::read_dir(folder.file(name)).expect("folder");
        let mut names: Vec<_> = entries
            .map(|entry| entry.expect("entry").file_name())
            .collect();
        names.sort();
        names
    };
    let kept = [
        ".meshaix-aaaaaaaaaaaaaaaa.tmp",
        ".meshaix-notes.tmp",
        "boat.meshaix",
        "other.tmp",
    ];

    leave_all();
    let mut session = start(&folder);
    open_file(&mut session, &path);
    assert_eq!(names("work"), kept);
    assert_eq!(names("app"), ["recent.json"]);

    leave_all();
    session.save_as(&path).expect("save").expect("clean");
    assert_eq!(names("work"), kept);
}
