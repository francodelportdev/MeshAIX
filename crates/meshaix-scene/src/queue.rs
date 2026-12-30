use std::io;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use meshaix_geometry::Cancellation;

use crate::{ChangedParts, PartNames, Scene, SceneError};

type Outcome = Result<ChangedParts, SceneError>;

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
    request: String,
    action: Action,
    cancellation: Cancellation,
    reply: Box<dyn FnOnce(Outcome) + Send>,
}

/// What a request does.
enum Action {
    OpenParts(PartNames),
    SetParts,
    TransformPart,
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

    /// Queues a request to create or change parts, and returns without waiting.
    pub fn set_parts(&self, request: String, reply: impl FnOnce(Outcome) + Send + 'static) {
        lock(&self.entry).add(request, Action::SetParts, reply);
    }

    /// Queues a request to move, turn or scale a part and the ones that follow it.
    pub fn transform_part(&self, request: String, reply: impl FnOnce(Outcome) + Send + 'static) {
        lock(&self.entry).add(request, Action::TransformPart, reply);
    }

    /// Cancels everything and queues a request that replaces the whole model.
    ///
    /// Its parts get the names in `names`, if they are there.
    pub fn open_parts(
        &self,
        request: String,
        names: PartNames,
        reply: impl FnOnce(Outcome) + Send + 'static,
    ) {
        let mut entry = lock(&self.entry);
        entry.cancel();
        entry.add(request, Action::OpenParts(names), reply);
    }

    /// Stops the current request and empties the queue. Requests already applied stay.
    pub fn cancel(&self) {
        lock(&self.entry).cancel();
    }
}

impl Entry {
    fn add(&self, request: String, action: Action, reply: impl FnOnce(Outcome) + Send + 'static) {
        let job = Job {
            request,
            action,
            cancellation: self.cancellation.clone(),
            reply: Box::new(reply),
        };
        if let Err(unsent) = self.jobs.send(job) {
            (unsent.0.reply)(Err(SceneError {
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
    for job in waiting {
        let outcome = run_job(&job, scene);
        (job.reply)(outcome);
    }
}

fn run_job(job: &Job, scene: &Mutex<Scene>) -> Outcome {
    // Works on a copy, so the model can be read during a slow request.
    let mut next = match job.action {
        Action::OpenParts(_) => Scene::default(),
        Action::SetParts | Action::TransformPart => lock(scene).clone(),
    };
    let outcome = match &job.action {
        Action::TransformPart => next.transform_part_unless(&job.request, &job.cancellation),
        Action::OpenParts(names) => {
            next.set_translated_parts(&job.request, names, &job.cancellation)
        }
        Action::SetParts => next.set_parts_unless(&job.request, &job.cancellation),
    };
    if job.cancellation.is_cancelled() {
        return Err(SceneError::cancelled());
    }
    let response = outcome?;
    *lock(scene) = next;
    Ok(response)
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // Each change is one step, so a panic cannot leave it half done.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
