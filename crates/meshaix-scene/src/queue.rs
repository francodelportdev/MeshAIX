use std::io;
use std::sync::mpsc::{Receiver, SendError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use meshaix_geometry::Cancellation;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::history::History;
use crate::names::translate_references;
use crate::work::Work;
use crate::{ChangedParts, Edit, ErrorCode, PartNames, Progress, SavedModel, Scene, SceneError};

pub type Outcome = Result<Response, SceneError>;

/// What a request changed, and what can be done after it.
#[derive(Clone, Debug, Serialize)]
pub struct Response {
    #[serde(flatten)]
    pub changed: ChangedParts,
    pub can_undo: bool,
    pub can_redo: bool,
    /// Tells whether only the agent can change the model from now on.
    pub is_agent_working: bool,
    /// One more than the one of the change before, so whoever follows the model sees if one is lost.
    pub version: u64,
    pub kind: ChangeKind,
    /// The whole model after the request, which is cheap to copy.
    #[serde(skip)]
    pub scene: Scene,
}

/// What the parts of a response are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    /// The ones that changed.
    Change,
    /// The ones of another model.
    Opened,
    /// All the ones of the model, for someone who starts to follow it.
    Whole,
}

type Watcher = Box<dyn Fn(Response) + Send>;

/// Applies requests to the open model one by one, in the order they arrive.
pub struct SceneQueue {
    scene: Arc<Mutex<Scene>>,
    entry: Arc<Mutex<Entry>>,
}

/// How many requests arrived until a moment. Tells whether the model may have changed after it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Checkpoint(u64);

/// Where requests come in.
pub struct Entry {
    jobs: Sender<Job>,
    arrived: Checkpoint,
    /// Tells whether only the agent can change the model.
    is_agent_working: bool,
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
    /// From here, the changes are one step. Receives the model before them.
    StartWork(Box<dyn FnOnce(Scene) + Send>),
    Watch(Watcher),
    /// Only tells that everything before it is done.
    Notify(Box<dyn FnOnce() + Send>),
}

struct Request {
    action: Action,
    cancellation: Cancellation,
    reply: Box<dyn FnOnce(Outcome) + Send>,
}

/// What a request does.
pub enum Action {
    Open(OpenRequest),
    OpenSaved(SavedModel, Box<dyn Fn(Progress) + Send>),
    /// Applies a JSON request.
    Edit(Edit, String),
    Undo,
    Redo,
    /// Makes one step of everything the agent did.
    KeepWork,
    /// Goes back to the model before the agent, as if it had done nothing.
    DiscardWork,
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
            entry: Arc::new(Mutex::new(Entry {
                jobs,
                arrived: Checkpoint::default(),
                is_agent_working: false,
                cancellation: Cancellation::default(),
                opening: Cancellation::default(),
            })),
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

    /// Calls `watcher` with the whole model, and then with every change, whoever makes it.
    ///
    /// It gets each one once, in order and before its answer. It replaces the one before.
    pub fn watch(&self, watcher: impl Fn(Response) + Send + 'static) {
        if lock(&self.entry)
            .jobs
            .send(Job::Watch(Box::new(watcher)))
            .is_err()
        {
            eprintln!("nobody can follow the model, because the engine stopped");
        }
    }

    /// Queues a change of the open model, and returns without waiting.
    ///
    /// It is one step to undo, unless it fails, is cancelled or leaves the model as it was.
    pub fn edit(&self, edit: Edit, request: String, reply: impl FnOnce(Outcome) + Send + 'static) {
        self.change(Action::Edit(edit, request), reply);
    }

    /// Queues going back one step. Without steps, nothing changes.
    pub fn undo(&self, reply: impl FnOnce(Outcome) + Send + 'static) {
        self.change(Action::Undo, reply);
    }

    /// Queues repeating the last step that was undone. Without steps, nothing changes.
    pub fn redo(&self, reply: impl FnOnce(Outcome) + Send + 'static) {
        self.change(Action::Redo, reply);
    }

    fn change(&self, action: Action, reply: impl FnOnce(Outcome) + Send + 'static) {
        let mut entry = lock(&self.entry);
        if entry.is_agent_working {
            drop(entry);
            reply(Err(SceneError::agent_working()));
            return;
        }
        let cancellation = entry.cancellation.clone();
        entry.add(action, cancellation, reply);
    }

    /// Lets only the agent change the model, until its work ends. Fails if it is already working.
    ///
    /// Calls `started` with the model it starts from, when the requests before it are done.
    pub fn start_work(
        &self,
        started: impl FnOnce(Scene) + Send + 'static,
    ) -> Result<Work, SceneError> {
        let mut entry = lock(&self.entry);
        if entry.is_agent_working {
            return Err(SceneError::agent_working());
        }
        if entry.jobs.send(Job::StartWork(Box::new(started))).is_err() {
            return Err(SceneError::engine_stopped());
        }
        entry.arrived.0 += 1;
        entry.is_agent_working = true;
        Ok(Work::new(self.scene.clone(), self.entry.clone()))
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
        if entry.is_agent_working {
            drop(entry);
            reply(Err(SceneError::agent_working()));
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
}

impl Entry {
    /// Queues the end of the work of the agent. From then on, anybody can change the model.
    pub fn end_work(&mut self, action: Action, reply: impl FnOnce(Outcome) + Send + 'static) {
        self.is_agent_working = false;
        self.add(action, Cancellation::default(), reply);
    }

    pub fn add(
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
            (unsent.reply)(Err(SceneError::engine_stopped()));
        }
    }

    fn cancel_changes(&mut self) {
        self.cancellation.cancel();
        self.cancellation = Cancellation::default();
    }
}

fn run_jobs(waiting: &Receiver<Job>, scene: &Mutex<Scene>) {
    let mut history = History::default();
    let mut version = 0;
    let mut watcher: Option<Watcher> = None;
    for job in waiting {
        let request = match job {
            Job::Request(request) => request,
            Job::StartWork(started) => {
                let before = lock(scene).clone();
                history.start_work(before.clone());
                version += 1;
                if let Some(watcher) = &watcher {
                    let changed = before.report_changes(&before, &[], Vec::new());
                    let kind = ChangeKind::Change;
                    watcher(describe(changed, &history, version, kind, before.clone()));
                }
                started(before);
                continue;
            }
            Job::Watch(new) => {
                let scene = lock(scene).clone();
                let every_part: Vec<usize> = (0..scene.parts().len()).collect();
                let changed = scene.report_changes(&Scene::default(), &every_part, Vec::new());
                new(describe(
                    changed,
                    &history,
                    version,
                    ChangeKind::Whole,
                    scene,
                ));
                watcher = Some(new);
                continue;
            }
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
        let outcome = outcome.map(|changed| {
            version += 1;
            let kind = match request.action {
                Action::Open(_) | Action::OpenSaved(..) => ChangeKind::Opened,
                _ => ChangeKind::Change,
            };
            describe(changed, &history, version, kind, lock(scene).clone())
        });
        if let (Some(watcher), Ok(response)) = (&watcher, &outcome) {
            watcher(response.clone());
        }
        (request.reply)(outcome);
    }
}

fn describe(
    changed: ChangedParts,
    history: &History,
    version: u64,
    kind: ChangeKind,
    scene: Scene,
) -> Response {
    Response {
        changed,
        can_undo: history.can_undo(),
        can_redo: history.can_redo(),
        is_agent_working: history.is_working(),
        version,
        kind,
        scene,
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
        Action::KeepWork | Action::DiscardWork => {
            let before = history.end_work().unwrap_or_else(|| current.clone());
            if matches!(action, Action::DiscardWork) || current.is_like(&before) {
                let changed = before.report_changes(&current, &[], Vec::new());
                (before, changed)
            } else {
                // Each change was already told, so only the steps are new.
                let changed = current.report_changes(&current, &[], Vec::new());
                history.record(before);
                (current, changed)
            }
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

pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // Each change is one step, so a panic cannot leave it half done.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
