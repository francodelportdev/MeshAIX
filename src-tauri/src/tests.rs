use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

use meshaix_project::{FileErrorCode, ProjectError, Session, Source, read_project, save_project};
use meshaix_scene::{Edit, ErrorCode, SavedModel, Scene, SceneError, SceneQueue};
use serde::Serialize;
use serde_json::{Value, json};
use tauri::async_runtime::block_on;
use tauri::ipc::{Channel, InvokeResponseBody};

use crate::failure::Failure;
use crate::keeper::Keeper;
use crate::project::{Origin, find_losses, finish_pending, read, settle, show};
use crate::scene::{Outcome, finish_change, send_changes, show_new};

/// Far more than any of these requests needs.
const PATIENCE: Duration = Duration::from_secs(60);

/// What the page sees of the app, without a window.
struct App {
    queue: Arc<SceneQueue>,
    keeper: Keeper,
    folder: PathBuf,
}

impl App {
    fn start() -> Self {
        Self::start_after(|_| {})
    }

    /// Starts after preparing the folder of the app, as another run of it would leave it.
    fn start_after(prepare: impl FnOnce(&Path)) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("meshaix-app-test-{}-{number}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        fs::create_dir(&folder).expect("folder");
        prepare(&folder);
        Self {
            queue: Arc::new(SceneQueue::start().expect("queue")),
            keeper: Keeper::start(folder.clone()).expect("keeper"),
            folder,
        }
    }

    /// Writes a project in a file of the folder.
    fn write(&self, name: &str, saved: &SavedModel) -> PathBuf {
        let path = self.folder.join(name);
        save_project(saved, &path, None).expect("file");
        path
    }

    /// Opens an example called Chest, and waits for it.
    fn open_example(&self) {
        let model = json!({
            "name": "Chest", "request": create("Box", 1), "materials": [], "names": {}
        });
        let (outcome, answers) = listen::<Outcome>();
        let model = serde_json::from_value(model).expect("model");
        let since = self.queue.checkpoint();
        show_new(&self.queue, &self.keeper, model, since, outcome);
        assert!(next(&answers)["Ok"].is_u64());
    }

    /// Opens something as the page does, and gives its progress and its answer.
    fn open(&self, origin: Origin, picked: Option<PathBuf>) -> (Receiver<Value>, Receiver<Value>) {
        let opening = self.queue.start_opening(self.queue.checkpoint());
        let project = self.ask(|session| read(session, origin, picked));
        let project = project.unwrap_or_else(|failure| panic!("{}", json!(failure)));
        let (progress, built) = listen();
        let (outcome, answers) = listen();
        show(
            &self.queue,
            self.keeper.clone(),
            project,
            opening,
            progress,
            outcome,
        );
        (built, answers)
    }

    fn open_file(&self, path: PathBuf) {
        let (_, answers) = self.open(Origin::Picked, Some(path));
        assert!(next(&answers)["Ok"].is_u64());
    }

    fn add_box(&self, name: &str) -> Receiver<Value> {
        let (outcome, answers) = listen();
        let reply = finish_change(&self.keeper, outcome);
        self.queue.edit(Edit::SetParts, create(name, 1), reply);
        answers
    }

    /// Adds a part, and takes a while to answer. Calls `during` before that.
    fn add_slowly(&self, name: &str, during: impl FnOnce() + Send + 'static) -> Receiver<Value> {
        let (outcome, answers) = listen();
        let reply = finish_change(&self.keeper, outcome);
        self.queue
            .edit(Edit::SetParts, create(name, 1), move |result| {
                thread::sleep(Duration::from_millis(200));
                during();
                reply(result);
            });
        answers
    }

    /// Does something with the project after everything that was asked before.
    fn ask<T: Send + 'static>(&self, task: impl FnOnce(&mut Session) -> T + Send + 'static) -> T {
        let answer = block_on(self.keeper.ask(task));
        answer.unwrap_or_else(|failure| panic!("{}", json!(failure)))
    }

    fn status(&self) -> Value {
        json!(self.ask(|session| session.status()))
    }

    /// Tells whether closing would lose something, as the window asks it.
    fn close(&self) -> bool {
        let (done, answer) = channel();
        settle(&self.queue, &self.keeper, move |is_lost| {
            done.send(is_lost).expect("somebody waits");
        });
        answer.recv_timeout(PATIENCE).expect("an answer")
    }
}

impl Drop for App {
    fn drop(&mut self) {
        if thread::panicking() {
            return;
        }
        // Windows does not delete a draft that is in use.
        let nowhere = self.folder.join("nowhere");
        self.ask(move |session| *session = Session::new(&nowhere));
        fs::remove_dir_all(&self.folder).expect("folder");
    }
}

/// A channel like the ones of the page, and what arrives through it.
fn listen<T: Serialize>() -> (Channel<T>, Receiver<Value>) {
    let (sender, received) = channel();
    let channel = Channel::new(move |body| {
        let InvokeResponseBody::Json(text) = body else {
            panic!("the page expects JSON");
        };
        // A test may end without reading everything.
        let _ = sender.send(serde_json::from_str(&text)?);
        Ok(())
    });
    (channel, received)
}

fn next(received: &Receiver<Value>) -> Value {
    received.recv_timeout(PATIENCE).expect("an answer")
}

fn create(name: &str, height: u32) -> String {
    let shape = json!({ "op": "box", "size": [1, 1, height] });
    json!({ "parts": [{ "name": name, "shape": shape }] }).to_string()
}

fn model(height: u32) -> SavedModel {
    let mut scene = Scene::default();
    scene.set_parts(&create("Box", height)).expect("a box");
    scene.to_saved()
}

/// A model that needs far longer to build than any test.
fn slow_model() -> SavedModel {
    let mut saved = model(1);
    let recipe = include_str!("../../examples/too-slow.json");
    saved.shapes[0].shape = Some(serde_json::from_str(recipe).expect("recipe"));
    saved
}

/// Leaves a draft, as an app that closes without warning.
fn leave_draft(folder: &Path, name: &str, saved: SavedModel) {
    let mut session = Session::new(folder);
    let source = Source::named(Some(name.to_owned()));
    session.open(source, SavedModel::default()).expect("open");
    session.change(saved);
    session.store().expect("draft");
}

#[test]
fn an_example_has_a_name_but_nothing_to_lose_until_it_changes() {
    let app = App::start();
    app.open_example();
    let status = app.status();
    assert_eq!(status["name"], "Chest");
    assert_eq!(status["has_file"], false);
    assert_eq!(status["kept"], "untouched");
    assert!(!app.close());

    assert!(next(&app.add_box("Lid"))["Ok"].is_u64());
    assert_eq!(app.status()["kept"], "draft");
    assert!(app.close());
}

#[test]
fn writes_each_change_in_the_file_of_the_project() {
    let app = App::start();
    let path = app.write("boat.meshaix", &model(1));
    app.open_file(path.clone());
    let status = app.status();
    assert_eq!(status["name"], "boat");
    assert_eq!(status["kept"], "saved");
    assert_eq!(status["recent"][0]["path"], json!(path));

    assert!(next(&app.add_box("Lid"))["Ok"].is_u64());
    assert_eq!(app.status()["kept"], "saved");
    assert_eq!(read_project(&path).expect("file").0.parts.len(), 2);
}

#[test]
fn opens_only_the_files_that_the_user_chose() {
    let app = App::start();
    let path = app.write("boat.meshaix", &model(1));
    let recent = |path: &PathBuf| Origin::Recent {
        path: path.to_str().expect("path").to_owned(),
    };
    let refused = |origin: Origin| {
        let result = app.ask(|session| read(session, origin, None));
        json!(result.err().expect("it must not open"))["code"].clone()
    };
    assert_eq!(refused(recent(&path)), "missing_file");
    assert_eq!(refused(Origin::Picked), "missing_file");
    assert_eq!(refused(Origin::Draft), "missing_file");

    app.open_file(path.clone());
    let (_, answers) = app.open(recent(&path), None);
    assert!(next(&answers)["Ok"].is_u64());
}

#[test]
fn closing_cancels_in_the_middle_of_opening() {
    let app = App::start();
    let slow = app.write("slow.meshaix", &slow_model());
    for has_changes in [false, true] {
        app.open_example();
        if has_changes {
            assert!(next(&app.add_box("Lid"))["Ok"].is_u64());
        }
        let parts = app.queue.scene().parts().len();
        let (progress, answers) = app.open(Origin::Picked, Some(slow.clone()));
        assert_eq!(next(&progress), json!({ "built": 0, "total": 1 }));
        let start = Instant::now();
        assert_eq!(app.close(), has_changes);
        assert!(start.elapsed() < Duration::from_secs(5), "it waited");
        assert_eq!(next(&answers)["Err"]["code"], "cancelled");
        assert_eq!(app.status()["name"], "Chest");
        assert_eq!(app.queue.scene().parts().len(), parts);
    }
}

#[test]
fn closing_waits_for_the_last_change() {
    let app = App::start();
    app.open_example();
    let change = app.add_slowly("Lid", || {});
    assert!(app.close(), "the change would be lost");
    assert!(next(&change)["Ok"].is_u64());
}

#[test]
fn ending_writes_the_last_change() {
    let app = App::start();
    app.open_example();
    let _answer = app.add_slowly("Lid", || {});
    assert!(finish_pending(&app.queue, &app.keeper, PATIENCE));
    // As the system would leave it, without asking anything else to the app.
    let drafts = fs::read_dir(app.folder.join("drafts")).expect("drafts");
    let [draft] = &drafts.collect::<Vec<_>>()[..] else {
        panic!("one draft");
    };
    let path = draft.as_ref().expect("draft").path().join("draft.meshaix");
    let (saved, _) = read_project(&path).expect("a model");
    let written = Scene::from_saved(&saved, &Default::default(), &|_| {}).expect("a model");
    assert_eq!(written.parts().len(), 2);
}

#[test]
fn ending_does_not_wait_forever() {
    let app = App::start();
    let (free, blocked) = channel::<()>();
    app.queue.after_pending(move || {
        let _ = blocked.recv();
    });
    assert!(!finish_pending(
        &app.queue,
        &app.keeper,
        Duration::from_millis(50)
    ));
    drop(free);
}

#[test]
fn a_draft_stays_if_opening_it_is_cancelled() {
    let app = App::start_after(|folder| leave_draft(folder, "Slow", slow_model()));
    let (progress, answers) = app.open(Origin::Draft, None);
    next(&progress);
    app.queue.cancel_opening();
    assert_eq!(next(&answers)["Err"]["code"], "cancelled");
    let draft = app.ask(|session| session.abandoned_draft()).expect("draft");
    assert_eq!(json!(draft)["name"], "Slow");
}

#[test]
fn a_draft_stays_if_the_agent_is_working() {
    let app = App::start_after(|folder| leave_draft(folder, "Boat", model(1)));
    let work = app.queue.start_work(|_| {}).expect("the work");
    let (_, answers) = app.open(Origin::Draft, None);
    assert_eq!(next(&answers)["Err"]["code"], "agent_working");
    let draft = app.ask(|session| session.abandoned_draft()).expect("draft");
    assert_eq!(json!(draft)["name"], "Boat");
    drop(work);
}

#[test]
fn a_draft_that_does_not_open_gives_way_to_the_next_one() {
    let app = App::start_after(|folder| {
        leave_draft(folder, "Good", model(1));
        // The order comes from the clock of the disk, which may be slow.
        thread::sleep(Duration::from_millis(50));
        let mut broken = model(1);
        broken.shapes[0].shape = Some(json!({ "op": "nothing" }));
        leave_draft(folder, "Broken", broken);
    });
    let (_, answers) = app.open(Origin::Draft, None);
    assert_eq!(next(&answers)["Err"]["code"], "invalid_project");
    let draft = app.ask(|session| session.abandoned_draft()).expect("draft");
    assert_eq!(json!(draft)["name"], "Good");
}

#[test]
fn a_recovered_draft_is_still_a_draft() {
    let app = App::start_after(|folder| leave_draft(folder, "Boat", model(1)));
    let (_, answers) = app.open(Origin::Draft, None);
    assert!(next(&answers)["Ok"].is_u64());
    let status = app.status();
    assert_eq!(status["name"], "Boat");
    assert_eq!(status["kept"], "draft");
    assert!(app.close());
}

#[test]
fn answers_with_the_version_that_the_page_receives() {
    let app = App::start();
    app.open_example();
    let (updates, received) = listen();
    send_changes(&app.queue, updates);
    let whole = next(&received);
    assert_eq!(
        (&whole["kind"], &whole["version"]),
        (&json!("whole"), &json!(1))
    );
    let answer = next(&app.add_box("Lid"));
    let change = next(&received);
    assert_eq!(answer["Ok"], change["version"]);
    assert_eq!(change["parts"][0]["name"], "Lid");
}

#[test]
fn does_not_open_over_a_change_that_arrives_after_asking() {
    let app = App::start();
    app.open_example();
    let (outcome, late) = listen();
    let pending = app.add_slowly("Lid", {
        let (queue, keeper) = (app.queue.clone(), app.keeper.clone());
        move || {
            let reply = finish_change(&keeper, outcome);
            queue.edit(Edit::SetParts, create("Handle", 1), reply);
        }
    });
    let leaving = block_on(find_losses(&app.queue, &app.keeper));
    let leaving = leaving.unwrap_or_else(|failure| panic!("{}", json!(failure)));
    assert!(leaving.is_lost, "it waits for the change before");
    assert!(pending.try_recv().is_ok());

    let (progress, _built) = listen();
    let (outcome, answers) = listen();
    show(
        &app.queue,
        app.keeper.clone(),
        (model(1), Source::named(None)),
        app.queue.start_opening(leaving.since),
        progress,
        outcome,
    );
    assert_eq!(next(&answers)["Err"]["code"], "model_changed");
    assert!(next(&late)["Ok"].is_u64());
    assert_eq!(app.status()["name"], "Chest");
}

#[test]
fn writes_only_the_last_of_several_changes_and_tells_it_once() {
    let app = App::start();
    let path = app.write("boat.meshaix", &model(1));
    app.open_file(path.clone());
    let (updates, statuses) = listen();
    app.keeper.watch(updates);
    assert_eq!(
        next(&statuses)["kept"],
        "saved",
        "it starts with the current one"
    );

    let (release, wait) = channel::<()>();
    app.keeper.run(move |_| wait.recv().expect("release"));
    for height in 2..=4 {
        let mut scene = Scene::default();
        scene.set_parts(&create("Box", height)).expect("a box");
        app.keeper.store(scene);
    }
    release.send(()).expect("the keeper waits");
    app.status();
    let kept: Vec<Value> = statuses
        .try_iter()
        .map(|status| status["kept"].clone())
        .collect();
    assert_eq!(kept, ["saving", "saved"]);
    let (saved, _) = read_project(&path).expect("file");
    let recipe = saved.shapes[0].shape.as_ref().expect("recipe");
    assert_eq!(recipe["size"], json!([1, 1, 4]));
}

#[test]
fn a_failure_has_the_code_that_the_page_explains() {
    let error = SceneError {
        code: ErrorCode::UnknownPart,
        part: "\"lid\"".to_owned(),
        problem: "there are no parts yet".to_owned(),
    };
    let failure = json!(Failure::from(error.clone()));
    assert_eq!(
        failure,
        json!({ "code": "unknown_part", "detail": error.to_string() })
    );

    let error = ProjectError::Changed;
    assert_eq!(error.code(), FileErrorCode::ChangedFile);
    let detail = error.to_string();
    assert_eq!(
        json!(Failure::from(error)),
        json!({ "code": "changed_file", "detail": detail })
    );
    assert_eq!(
        json!(Failure::stopped("the engine"))["code"],
        "engine_stopped"
    );
}
