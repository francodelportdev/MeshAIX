use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use meshaix_scene::SceneQueue;
use tauri::{AppHandle, Manager};

use crate::crash::CrashRecord;
use crate::keeper::Keeper;
use crate::project::finish_pending;

/// Windows gives about 5 seconds to an app when the session ends.
const PATIENCE: Duration = Duration::from_secs(3);

/// Closes the app in order, also when it is the system that ends it.
pub struct Ending {
    app: AppHandle,
    record: Option<Arc<CrashRecord>>,
    has_finished: AtomicBool,
}

impl Ending {
    /// Prepares the end of an app that is about to run.
    pub fn new(app: AppHandle, record: Option<Arc<CrashRecord>>) -> Arc<Self> {
        Arc::new(Self {
            app,
            record,
            has_finished: AtomicBool::new(false),
        })
    }

    /// Writes the last changes and deletes the crash record. Only the first call does it.
    pub fn finish(&self) {
        if self.has_finished.swap(true, Ordering::AcqRel) {
            return;
        }
        // Without them, the app ends before it starts.
        let queue = self.app.try_state::<SceneQueue>();
        let keeper = self.app.try_state::<Keeper>();
        if let (Some(queue), Some(keeper)) = (queue, keeper)
            && !finish_pending(&queue, &keeper, PATIENCE)
        {
            eprintln!("the app closed before the last changes were written");
        }
        let closed = self.record.as_ref().map_or(Ok(()), |record| record.close());
        if let Err(error) = closed {
            eprintln!("could not delete the crash record: {error}");
        }
    }
}

/// Closes the app when the system asks for it, as when the session ends.
///
/// Windows and macOS already close the app by themselves.
#[cfg(unix)]
pub fn follow_signals(app: &AppHandle) {
    use tauri::async_runtime;
    use tokio::signal::unix::{SignalKind, signal};

    let kinds = [
        SignalKind::terminate(),
        SignalKind::hangup(),
        SignalKind::interrupt(),
    ];
    for kind in kinds {
        let app = app.clone();
        async_runtime::spawn(async move {
            match signal(kind) {
                Ok(mut signals) => {
                    signals.recv().await;
                    app.exit(0);
                }
                Err(error) => eprintln!("could not listen to the system: {error}"),
            }
        });
    }
}

/// Finishes when the display goes away, as when the session ends.
///
/// GTK ends the app at once after this message, so there is no other moment to do it.
#[cfg(target_os = "linux")]
pub fn follow_display(ending: &Arc<Ending>) {
    use gtk::glib::{log_set_writer_func, log_writer_default};

    let ending = Arc::clone(ending);
    log_set_writer_func(move |level, fields| {
        let outcome = log_writer_default(level, fields);
        let mut texts = fields.iter().filter(|field| field.key() == "MESSAGE");
        if texts.any(|field| field.value_str().is_some_and(is_display_lost)) {
            ending.finish();
        }
        outcome
    });
}

#[cfg(target_os = "linux")]
fn is_display_lost(message: &str) -> bool {
    [
        "Lost connection to Wayland",
        "Error reading events from display",
        "Error flushing display",
        "dispatching to Wayland display",
        "lost its connection to the display",
        "Fatal IO error",
    ]
    .iter()
    .any(|known| message.contains(known))
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn knows_when_the_display_goes_away() {
        assert!(is_display_lost("Lost connection to Wayland compositor."));
        assert!(is_display_lost(
            "Error reading events from display: Broken pipe"
        ));
        assert!(!is_display_lost("Unable to load the cursor theme"));
    }
}
