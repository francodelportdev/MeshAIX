use std::io;
use std::sync::mpsc::{Receiver, SendError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use meshaix_geometry::Cancellation;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::history::History;
use crate::names::translate_references;
use crate::{ChangedParts, Edit, ErrorCode, PartNames, Progress, SavedModel, Scene, SceneError};

type Outcome = Result<Response, SceneError>;

/// What a request changed, and what can be done after it.
#[derive(Clone, Debug, Serialize)]
pub struct Response {
    #[serde(flatten)]
    pub changed: ChangedParts,
    pub can_undo: bool,
    pub can_redo: bool,
    /// The whole model after the request, which is cheap to copy.
    #[serde(skip)]
    pub scene: Scene,
}

/// Applies requests to the open model one by one, in the order they arrive.
pub struct SceneQueue {
    scene: Arc<Mutex<Scene>>,
    entry: Mutex<Entry>,
}

/// How many requests arrived until a moment. Tells whether the model may have changed after it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Checkpoint(u64);

/// Where requests come in.
struct Entry {
    jobs: Sender<Job>,
    arrived: Checkpoint,
    /// Shared by every change since the last cancellation.
    cancellation: Cancellation,
    /// The one of the last model to open. Apart, so cancelling it keeps the changes.
    opening: Cancellation,
}

/// A model that is going to open. It can be cancelled before it reaches the queue.
pub struct Opening {
    since: Checkpoint,
    cancellation: Cancellation,
}

enum Job {
    Request(Request),
    /// Only tells that everything before it is done.
    Notify(Box<dyn FnOnce() + Send>),
}

struct Request {
    action: Action,
    cancellation: Cancellation,
    reply: Box<dyn FnOnce(Outcome) + Send>,
}

/// What a request does.
enum Action {
    Open(OpenRequest),
    OpenSaved(SavedModel, Box<dyn Fn(Progress) + Send>),
    /// Applies a JSON request.
    Edit(Edit, String),
    Undo,
    Redo,
}

/// A whole model to open.
#[derive(Default)]
pub struct OpenRequest {
    /// The parts to create, as in `set_parts`.
    pub parts: String,
    /// Requests of `set_material` for those parts.
    pub materials: Vec<Value>,
    /// The names of the parts in another language. The ones that are missing stay as they are.
    pub names: PartNames,
}

impl SceneQueue {
    /// Starts an empty model and the thread that calculates.
    pub fn start() -> io::Result<Self> {
        let scene = Arc::new(Mutex::new(Scene::default()));
        let (jobs, waiting) = channel();
        let shared = scene.clone();
        thread::Builder::new()
            .name("scene-queue".to_owned())
            .spawn(move || run_jobs(&waiting, &shared))?;
        Ok(Self {
            scene,
            entry: Mutex::new(Entry {
                jobs,
                arrived: Checkpoint::default(),
                cancellation: Cancellation::default(),
                opening: Cancellation::default(),
            }),
        })
    }

    /// Copies the open model as it is now, which is cheap.
    pub fn scene(&self) -> Scene {
        lock(&self.scene).clone()
    }

    /// Marks this moment, to open another model later only if nothing else was asked.
    pub fn checkpoint(&self) -> Checkpoint {
        lock(&self.entry).arrived
    }

    /// Calls `done` when every request before it has its answer, also the cancelled ones.
    pub fn after_pending(&self, done: impl FnOnce() + Send + 'static) {
        if let Err(SendError(Job::Notify(done))) =
            lock(&self.entry).jobs.send(Job::Notify(Box::new(done)))
        {
            // Without the thread, nothing is pending.
            done();
        }
    }

    /// Queues a change of the open model, and returns without waiting.
    ///
    /// It is one step to undo, unless it fails, is cancelled or leaves the model as it was.
    pub fn edit(&self, edit: Edit, request: String, reply: impl FnOnce(Outcome) + Send + 'static) {
        lock(&self.entry).change(Action::Edit(edit, request), reply);
    }

    /// Queues going back one step. Without steps, nothing changes.
    pub fn undo(&self, reply: impl FnOnce(Outcome) + Send + 'static) {
        lock(&self.entry).change(Action::Undo, reply);
    }

    /// Queues repeating the last step that was undone. Without steps, nothing changes.
    pub fn redo(&self, reply: impl FnOnce(Outcome) + Send + 'static) {
        lock(&self.entry).change(Action::Redo, reply);
    }

    /// Starts opening a model, and cancels the one that was opening before.
    ///
    /// It fails to open if another request arrived after `since`.
    pub fn start_opening(&self, since: Checkpoint) -> Opening {
        let mut entry = lock(&self.entry);
        entry.opening.cancel();
        entry.opening = Cancellation::default();
        Opening {
            since,
            cancellation: entry.opening.clone(),
        }
    }

    /// Stops the model that is opening, if any. The changes of the open one stay in the queue.
    pub fn cancel_opening(&self) {
        lock(&self.entry).opening.cancel();
    }

    /// Cancels everything and queues a request that replaces the whole model and its history.
    ///
    /// If another request arrived after `since`, it fails and cancels nothing.
    pub fn open(
        &self,
        request: OpenRequest,
        since: Checkpoint,
        reply: impl FnOnce(Outcome) + Send + 'static,
    ) {
        self.replace(Action::Open(request), self.start_opening(since), reply);
    }

    /// Like `open`, for a model that was saved. Calls `on_progress` from the thread that builds it.
    pub fn open_saved(
        &self,
        saved: SavedModel,
        opening: Opening,
        on_progress: impl Fn(Progress) + Send + 'static,
        reply: impl FnOnce(Outcome) + Send + 'static,
    ) {
        let action = Action::OpenSaved(saved, Box::new(on_progress));
        self.replace(action, opening, reply);
    }

    fn replace(
        &self,
        action: Action,
        opening: Opening,
        reply: impl FnOnce(Outcome) + Send + 'static,
    ) {
        let mut entry = lock(&self.entry);
        if opening.cancellation.is_cancelled() {
            drop(entry);
            reply(Err(SceneError::cancelled()));
            return;
        }
        if entry.arrived != opening.since {
            drop(entry);
            let problem = "the open model got another request before this one".to_owned();
            reply(Err(SceneError::of_model(ErrorCode::ModelChanged, problem)));
            return;
        }
        entry.cancel_changes();
        entry.add(action, opening.cancellation, reply);
    }

    /// Stops the current request and empties the queue. Requests already applied stay.
    pub fn cancel(&self) {
        let mut entry = lock(&self.entry);
        entry.opening.cancel();
        entry.cancel_changes();
    }
}

impl Entry {
    fn change(&mut self, action: Action, reply: impl FnOnce(Outcome) + Send + 'static) {
        self.add(action, self.cancellation.clone(), reply);
    }

    fn add(
        &mut self,
        action: Action,
        cancellation: Cancellation,
        reply: impl FnOnce(Outcome) + Send + 'static,
    ) {
        self.arrived.0 += 1;
        let request = Request {
            action,
            cancellation,
            reply: Box::new(reply),
        };
        if let Err(SendError(Job::Request(unsent))) = self.jobs.send(Job::Request(request)) {
            (unsent.reply)(Err(SceneError {
                code: ErrorCode::EngineStopped,
                part: String::new(),
                problem: "the engine stopped. Restart the app".to_owned(),
            }));
        }
    }

    fn cancel_changes(&mut self) {
        self.cancellation.cancel();
        self.cancellation = Cancellation::default();
    }
}

fn run_jobs(waiting: &Receiver<Job>, scene: &Mutex<Scene>) {
    let mut history = History::default();
    for job in waiting {
        let request = match job {
            Job::Request(request) => request,
            Job::Notify(done) => {
                done();
                continue;
            }
        };
        let mut outcome = run_request(&request.action, &request.cancellation, scene, &mut history);
        if outcome.is_err() && request.cancellation.is_cancelled() {
            // Building a shape gives its own error when it is stopped.
            outcome = Err(SceneError::cancelled());
        }
        (request.reply)(outcome.map(|changed| Response {
            changed,
            can_undo: history.can_undo(),
            can_redo: history.can_redo(),
            scene: lock(scene).clone(),
        }));
    }
}

fn run_request(
    action: &Action,
    cancellation: &Cancellation,
    scene: &Mutex<Scene>,
    history: &mut History,
) -> Result<ChangedParts, SceneError> {
    if cancellation.is_cancelled() {
        return Err(SceneError::cancelled());
    }
    // Works on copies, so the model can be read during a slow request.
    let current = lock(scene).clone();
    let (next, changed) = match action {
        Action::Open(request) => open(build_parts(request, cancellation)?, history),
        Action::OpenSaved(saved, on_progress) => open(
            Scene::from_saved(saved, cancellation, on_progress)?,
            history,
        ),
        Action::Edit(edit, request) => {
            let mut next = current.clone();
            let changed = next.edit_unless(*edit, request, cancellation)?;
            if next.is_like(&current) {
                // The answer must describe the model that stays, without the tiny differences.
                let named: Vec<usize> = changed
                    .parts
                    .iter()
                    .filter_map(|part| current.find_index(&part.part_id).ok())
                    .collect();
                return Ok(current.report_changes(&current, &named, Vec::new()));
            }
            history.record(current);
            (next, changed)
        }
        Action::Undo | Action::Redo => {
            let next = match action {
                Action::Undo => history.undo(&current),
                _ => history.redo(&current),
            };
            let next = next.unwrap_or_else(|| current.clone());
            let changed = next.report_changes(&current, &[], Vec::new());
            (next, changed)
        }
    };
    *lock(scene) = next;
    Ok(changed)
}

/// Starts another model, without the steps of the one before.
fn open(scene: Scene, history: &mut History) -> (Scene, ChangedParts) {
    *history = History::default();
    let every_part: Vec<usize> = (0..scene.parts().len()).collect();
    let changed = scene.report_changes(&Scene::default(), &every_part, Vec::new());
    (scene, changed)
}

fn build_parts(request: &OpenRequest, cancellation: &Cancellation) -> Result<Scene, SceneError> {
    let mut scene = Scene::default();
    scene.set_translated_parts(&request.parts, &request.names, cancellation)?;
    let mut materials = request.materials.clone();
    translate_references(&mut materials, &request.names);
    for material in materials {
        scene.edit_unless(Edit::SetMaterial, &material.to_string(), cancellation)?;
    }
    Ok(scene)
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // Each change is one step, so a panic cannot leave it half done.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
