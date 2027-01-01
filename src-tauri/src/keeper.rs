use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use meshaix_project::{Session, Source, Status};
use meshaix_scene::Scene;
use tauri::async_runtime;
use tauri::ipc::Channel;

use crate::failure::Failure;

/// Writes the open project in its own thread, so a slow disk never stops the interface.
///
/// Everything about the project goes through it, in order.
#[derive(Clone)]
pub struct Keeper {
    tasks: Sender<Task>,
}

enum Task {
    Store(Box<Scene>),
    Do(Box<dyn FnOnce(&mut Desk) + Send>),
}

/// What the thread works with.
struct Desk {
    session: Session,
    watcher: Option<Channel<Status>>,
    shown: Option<Status>,
}

impl Keeper {
    /// Starts the thread. `folder` is the one of the app, for the drafts and the last projects.
    pub fn start(folder: PathBuf) -> io::Result<Self> {
        let (tasks, waiting) = mpsc::channel();
        thread::Builder::new()
            .name("project-keeper".to_owned())
            .spawn(move || run(&waiting, Session::new(&folder)))?;
        Ok(Self { tasks })
    }

    /// Follows another model, which is already on screen.
    pub fn open(&self, source: Source, scene: Scene) {
        self.send(Task::Do(Box::new(move |desk| {
            report(desk.session.open(source, scene.to_saved()));
            // What was recovered is not in its file yet.
            report(desk.session.store());
        })));
    }

    /// Writes a change of the model, unless a newer one is already waiting.
    pub fn store(&self, scene: Scene) {
        self.send(Task::Store(Box::new(scene)));
    }

    /// Sends the status to the interface, now and every time that it changes.
    pub fn watch(&self, updates: Channel<Status>) {
        self.send(Task::Do(Box::new(move |desk| {
            desk.watcher = Some(updates);
            desk.shown = None;
        })));
    }

    /// Does something with the project, without waiting.
    pub fn run(&self, task: impl FnOnce(&mut Session) + Send + 'static) {
        self.send(Task::Do(Box::new(move |desk| task(&mut desk.session))));
    }

    /// Does something with the project, and waits for the result.
    pub async fn ask<T: Send + 'static>(
        &self,
        task: impl FnOnce(&mut Session) -> T + Send + 'static,
    ) -> Result<T, Failure> {
        let (reply, mut answer) = async_runtime::channel(1);
        self.send(Task::Do(Box::new(move |desk| {
            let result = task(&mut desk.session);
            // The interface must know the new status before the answer.
            desk.show();
            if reply.try_send(result).is_err() {
                eprintln!("nobody waits for an answer about the project");
            }
        })));
        answer
            .recv()
            .await
            .ok_or_else(|| Failure::stopped("the part that saves"))
    }

    fn send(&self, task: Task) {
        if self.tasks.send(task).is_err() {
            eprintln!("the part that saves the project stopped");
        }
    }
}

impl Desk {
    fn show(&mut self) {
        let Some(watcher) = &self.watcher else {
            return;
        };
        let status = self.session.status();
        if self.shown.as_ref() == Some(&status) {
            return;
        }
        if let Err(error) = watcher.send(status.clone()) {
            eprintln!("could not show the status of the project: {error}");
        }
        self.shown = Some(status);
    }
}

/// Prints a problem that does not put the project at risk.
pub fn report(result: io::Result<()>) {
    if let Err(error) = result {
        eprintln!("could not update the files of the app: {error}");
    }
}

fn run(waiting: &Receiver<Task>, mut session: Session) {
    for problem in session.find_abandoned() {
        eprintln!("could not look at a draft: {problem}");
    }
    let mut desk = Desk {
        session,
        watcher: None,
        shown: None,
    };
    let mut next = None;
    while let Some(task) = next.take().or_else(|| waiting.recv().ok()) {
        match task {
            Task::Store(mut scene) => {
                // Only the last of several changes in a row is worth writing.
                while let Ok(task) = waiting.try_recv() {
                    match task {
                        Task::Store(newer) => scene = newer,
                        other => {
                            next = Some(other);
                            break;
                        }
                    }
                }
                desk.session.change(scene.to_saved());
                desk.show();
                report(desk.session.store());
            }
            Task::Do(act) => act(&mut desk),
        }
        desk.show();
    }
}
