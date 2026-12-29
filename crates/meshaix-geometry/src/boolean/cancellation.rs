use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use manifold_rust::cancel::CancelToken;

/// Stops the shapes being built with it, from any thread. Clones share the same state.
#[derive(Clone, Debug, Default)]
pub struct Cancellation(Arc<Mutex<State>>);

#[derive(Debug, Default)]
struct State {
    is_cancelled: bool,
    running: CancelToken,
}

impl Cancellation {
    /// Stops the current operation and every later one.
    pub fn cancel(&self) {
        let mut state = self.lock();
        state.is_cancelled = true;
        state.running.cancel();
    }

    /// Tells whether `cancel` was called.
    pub fn is_cancelled(&self) -> bool {
        self.lock().is_cancelled
    }

    /// Makes `cancel` stop the operations that use this token.
    pub(super) fn watch(&self, token: &CancelToken) {
        let mut state = self.lock();
        if state.is_cancelled {
            token.cancel();
        }
        state.running = token.clone();
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        // Each change is one step, so a panic cannot leave it half done.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
