mod benchmark;
mod scene;

use meshaix_scene::SceneQueue;
use tauri::webview::PageLoadEvent;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let queue = SceneQueue::start().expect("error while starting the geometry engine");
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(queue)
        // The window starts hidden, or it would flash white before the theme is ready.
        .on_page_load(|webview, page| {
            if page.event() != PageLoadEvent::Finished {
                return;
            }
            if let Err(error) = webview.window().show() {
                eprintln!("could not show the window: {error}");
            }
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
