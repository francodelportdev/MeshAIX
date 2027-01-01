use std::sync::{Arc, Mutex};

use meshaix_geometry::Cancellation;

use crate::queue::{Action, Entry, Outcome, lock};
use crate::{Edit, Scene};

/// The only one that can change the model while it exists. All its changes are one step to undo.
///
/// Dropping it keeps what was done, so a failure never leaves the model blocked.
pub struct Work {
    scene: Arc<Mutex<Scene>>,
    entry: Arc<Mutex<Entry>>,
    cancellation: Cancellation,
    has_ended: bool,
}

impl Work {
    pub(crate) fn new(scene: Arc<Mutex<Scene>>, entry: Arc<Mutex<Entry>>) -> Self {
        Self {
            scene,
            entry,
            cancellation: Cancellation::default(),
            has_ended: false,
        }
    }

    /// Copies the model as it is now, which is cheap.
    pub fn scene(&self) -> Scene {
        lock(&self.scene).clone()
    }

    /// Queues a change, and returns without waiting.
    pub fn edit(&self, edit: Edit, request: String, reply: impl FnOnce(Outcome) + Send + 'static) {
        let action = Action::Edit(edit, request);
        lock(&self.entry).add(action, self.cancellation.clone(), reply);
    }

    /// Makes one step of all the changes. If the model ends as it was, there is no step.
    pub fn finish(mut self, reply: impl FnOnce(Outcome) + Send + 'static) {
        self.end(Action::KeepWork, reply);
    }

    /// Stops the current change and goes back to the exact model before the work.
    ///
    /// What could be undone or redone before it, still can.
    pub fn cancel(mut self, reply: impl FnOnce(Outcome) + Send + 'static) {
        self.cancellation.cancel();
        self.end(Action::DiscardWork, reply);
    }

    fn end(&mut self, action: Action, reply: impl FnOnce(Outcome) + Send + 'static) {
        self.has_ended = true;
        lock(&self.entry).end_work(action, reply);
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        if !self.has_ended {
            self.end(Action::KeepWork, |_| {});
        }
    }
}
