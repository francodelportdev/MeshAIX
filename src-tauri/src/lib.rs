mod benchmark;
mod scene;

use std::thread;
use std::time::Duration;

use meshaix_scene::SceneQueue;
use tauri::webview::PageLoadEvent;
use tauri::{Manager, Window};

const MAX_HIDDEN_TIME: Duration = Duration::from_secs(3);

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let queue = SceneQueue::start().expect("error while starting the geometry engine");
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(queue)
        // The window starts hidden, or it would flash white before the theme is ready.
        .on_page_load(|webview, page| {
            if page.event() == PageLoadEvent::Finished {
                show_window(&webview.window());
            }
        })
        .setup(|app| {
            for window in app.webview_windows().into_values() {
                // A page that fails or never ends would leave the app running without a window.
                thread::spawn(move || {
                    thread::sleep(MAX_HIDDEN_TIME);
                    show_window(&window.as_ref().window());
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            benchmark::print_benchmark_result,
            benchmark::benchmark_mesh,
            scene::open_parts,
            scene::set_parts,
            scene::transform_part,
            scene::cancel_parts,
            scene::part_mesh
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

/// Shows the window, unless it already is or the user closed it.
fn show_window(window: &Window) {
    let shown = window
        .is_visible()
        .and_then(|is_visible| if is_visible { Ok(()) } else { window.show() });
    if let Err(error) = shown {
        eprintln!("could not show the window: {error}");
    }
}
