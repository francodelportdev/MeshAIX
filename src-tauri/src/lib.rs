mod benchmark;
mod scene;
mod window;

use meshaix_scene::SceneQueue;
use window::PageReady;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let queue = SceneQueue::start().expect("error while starting the geometry engine");
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(queue)
        .manage(PageReady::default())
        .setup(|app| {
            window::show_without_page(app);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            benchmark::print_benchmark_result,
            benchmark::benchmark_mesh,
            scene::open_parts,
            scene::edit_scene,
            scene::undo,
            scene::redo,
            scene::cancel_parts,
            scene::part_mesh,
            scene::preview_transform,
            window::show_window
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
