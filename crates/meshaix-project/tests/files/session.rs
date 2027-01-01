use std::fs;
use std::path::Path;

use meshaix_project::{FileErrorCode, Kept, Session, Source, read_project};
use meshaix_scene::SavedModel;

use crate::common::{Folder, scene_of};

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
    session.find_abandoned().expect("drafts");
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
