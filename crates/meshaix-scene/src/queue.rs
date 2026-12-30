use std::io;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use meshaix_geometry::Cancellation;
use serde::Serialize;
use serde_json::Value;

use crate::history::History;
use crate::names::translate_references;
use crate::{ChangedParts, Edit, ErrorCode, PartNames, Scene, SceneError};

type Outcome = Result<Response, SceneError>;

/// What a request changed, and what can be done after it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Response {
    #[serde(flatten)]
    pub changed: ChangedParts,
    pub can_undo: bool,
    pub can_redo: bool,
}

/// Applies requests to the open model one by one, in the order they arrive.
pub struct SceneQueue {
    scene: Arc<Mutex<Scene>>,
    entry: Mutex<Entry>,
}

/// Where requests come in.
struct Entry {
    jobs: Sender<Job>,
    /// Shared by every request since the last cancellation.
    cancellation: Cancellation,
}

struct Job {
    action: Action,
    cancellation: Cancellation,
    reply: Box<dyn FnOnce(Outcome) + Send>,
}

/// What a request does.
enum Action {
    Open(OpenRequest),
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
                cancellation: Cancellation::default(),
            }),
        })
    }

    /// Copies the open model as it is now, which is cheap.
    pub fn scene(&self) -> Scene {
        lock(&self.scene).clone()
    }

    /// Queues a change of the open model, and returns without waiting.
    ///
    /// It is one step to undo, unless it fails, is cancelled or leaves the model as it was.
    pub fn edit(&self, edit: Edit, request: String, reply: impl FnOnce(Outcome) + Send + 'static) {
        lock(&self.entry).add(Action::Edit(edit, request), reply);
    }

    /// Queues going back one step. Without steps, nothing changes.
    pub fn undo(&self, reply: impl FnOnce(Outcome) + Send + 'static) {
        lock(&self.entry).add(Action::Undo, reply);
    }

    /// Queues repeating the last step that was undone. Without steps, nothing changes.
    pub fn redo(&self, reply: impl FnOnce(Outcome) + Send + 'static) {
        lock(&self.entry).add(Action::Redo, reply);
    }

    /// Cancels everything and queues a request that replaces the whole model and its history.
    pub fn open(&self, request: OpenRequest, reply: impl FnOnce(Outcome) + Send + 'static) {
        let mut entry = lock(&self.entry);
        entry.cancel();
        entry.add(Action::Open(request), reply);
    }

    /// Stops the current request and empties the queue. Requests already applied stay.
    pub fn cancel(&self) {
        lock(&self.entry).cancel();
    }
}

impl Entry {
    fn add(&self, action: Action, reply: impl FnOnce(Outcome) + Send + 'static) {
        let job = Job {
            action,
            cancellation: self.cancellation.clone(),
            reply: Box::new(reply),
        };
        if let Err(unsent) = self.jobs.send(job) {
            (unsent.0.reply)(Err(SceneError {
                code: ErrorCode::EngineStopped,
                part: String::new(),
                problem: "the engine stopped. Restart the app".to_owned(),
            }));
        }
    }

    fn cancel(&mut self) {
        self.cancellation.cancel();
        self.cancellation = Cancellation::default();
    }
}

fn run_jobs(waiting: &Receiver<Job>, scene: &Mutex<Scene>) {
    let mut history = History::default();
    for job in waiting {
        let mut outcome = run_job(&job.action, &job.cancellation, scene, &mut history);
        if outcome.is_err() && job.cancellation.is_cancelled() {
            // Building a shape gives its own error when it is stopped.
            outcome = Err(SceneError::cancelled());
        }
        (job.reply)(outcome.map(|changed| Response {
            changed,
            can_undo: history.can_undo(),
            can_redo: history.can_redo(),
        }));
    }
}

fn run_job(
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
        Action::Open(request) => {
            let (next, changed) = open(request, cancellation)?;
            *history = History::default();
            (next, changed)
        }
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

fn open(
    request: &OpenRequest,
    cancellation: &Cancellation,
) -> Result<(Scene, ChangedParts), SceneError> {
    let mut scene = Scene::default();
    scene.set_translated_parts(&request.parts, &request.names, cancellation)?;
    let mut materials = request.materials.clone();
    translate_references(&mut materials, &request.names);
    for material in materials {
        scene.edit_unless(Edit::SetMaterial, &material.to_string(), cancellation)?;
    }
    let every_part: Vec<usize> = (0..scene.parts().len()).collect();
    let changed = scene.report_changes(&Scene::default(), &every_part, Vec::new());
    Ok((scene, changed))
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // Each change is one step, so a panic cannot leave it half done.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
