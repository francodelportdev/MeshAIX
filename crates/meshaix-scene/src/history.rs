use std::collections::VecDeque;

use crate::Scene;

const MAX_STEPS: usize = 100;

/// The models before and after the open one. Copies share their meshes, so keeping them is cheap.
#[derive(Default)]
pub struct History {
    past: VecDeque<Scene>,
    future: Vec<Scene>,
    /// The model before the work of the agent, while it lasts.
    work_start: Option<Scene>,
}

impl History {
    /// Joins the next changes in one step, until `end_work`.
    pub fn start_work(&mut self, before: Scene) {
        self.work_start = Some(before);
    }

    /// Tells whether the changes are being joined in one step.
    pub fn is_working(&self) -> bool {
        self.work_start.is_some()
    }

    /// Gives the model before the work, which is not a step yet.
    pub fn end_work(&mut self) -> Option<Scene> {
        self.work_start.take()
    }

    /// Adds a step, which can be undone to get `before`. What was undone cannot come back.
    pub fn record(&mut self, before: Scene) {
        if self.work_start.is_some() {
            return;
        }
        self.future.clear();
        self.past.push_back(before);
        if self.past.len() > MAX_STEPS {
            self.past.pop_front();
        }
    }

    /// Gives the model before the last step, if there is one.
    pub fn undo(&mut self, current: &Scene) -> Option<Scene> {
        let scene = self.past.pop_back()?;
        self.future.push(current.clone());
        Some(scene)
    }

    /// Gives the model after the last step that was undone, if there is one.
    pub fn redo(&mut self, current: &Scene) -> Option<Scene> {
        let scene = self.future.pop()?;
        self.past.push_back(current.clone());
        Some(scene)
    }

    /// Tells whether there is a step to undo.
    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    /// Tells whether there is a step to redo.
    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }
}
