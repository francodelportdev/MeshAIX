use std::io;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::Duration;

/// Runs an action after a while, unless it is dropped before.
pub struct Timer {
    // Dropping it closes the channel, which wakes the thread so it can end.
    _alive: Sender<()>,
}

impl Timer {
    /// Starts counting on its own thread.
    pub fn start(duration: Duration, action: impl FnOnce() + Send + 'static) -> io::Result<Self> {
        let (alive, dropped) = channel();
        thread::Builder::new()
            .name("engine-timer".to_owned())
            .spawn(move || {
                if dropped.recv_timeout(duration) == Err(RecvTimeoutError::Timeout) {
                    action();
                }
            })?;
        Ok(Self { _alive: alive })
    }
}
