use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use tauri::{App, Manager, State, WebviewWindow};

const MAX_HIDDEN_TIME: Duration = Duration::from_secs(3);

/// Tells whether the page is on screen, with its own bar to move and close the window.
#[derive(Default)]
pub struct PageReady(AtomicBool);

impl PageReady {
    /// Tells whether the page can answer.
    pub fn is_ready(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

/// Shows the window, which starts hidden so it does not flash white before the theme is ready.
#[tauri::command]
pub fn show_window(window: WebviewWindow, is_ready: State<'_, PageReady>) -> Result<(), String> {
    is_ready.0.store(true, Ordering::Release);
    // A slow page may arrive after the window got the bar of the system. macOS always has its own.
    if !cfg!(target_os = "macos") {
        window
            .set_decorations(false)
            .map_err(|error| error.to_string())?;
    }
    window.show().map_err(|error| error.to_string())
}

/// Shows the window with the bar of the system if the page fails or never ends.
///
/// Without it, the app would run without a window, or with one that is hard to close.
pub fn show_without_page(app: &App) {
    for window in app.webview_windows().into_values() {
        thread::spawn(move || {
            thread::sleep(MAX_HIDDEN_TIME);
            if window.state::<PageReady>().is_ready() {
                return;
            }
            if let Err(error) = show_with_system_bar(&window) {
                eprintln!("could not show the window: {error}");
            }
        });
    }
}

fn show_with_system_bar(window: &WebviewWindow) -> tauri::Result<()> {
    #[cfg(target_os = "linux")]
    remove_empty_bar(window)?;
    window.set_decorations(true)?;
    window.show()
}

/// On Wayland, a window without decorations gets an empty bar that hides the one of the system.
#[cfg(target_os = "linux")]
fn remove_empty_bar(window: &WebviewWindow) -> tauri::Result<()> {
    use gtk::prelude::GtkWindowExt;

    let target = window.clone();
    window.run_on_main_thread(move || match target.gtk_window() {
        Ok(gtk_window) => gtk_window.set_titlebar(None::<&gtk::Widget>),
        Err(error) => eprintln!("could not restore the bar of the system: {error}"),
    })
}
