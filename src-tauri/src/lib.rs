mod benchmark;
mod failure;
mod keeper;
mod project;
mod scene;
mod window;

use keeper::Keeper;
use meshaix_scene::SceneQueue;
use project::PickedFile;
use tauri::{Manager, WindowEvent};
use window::PageReady;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let queue = SceneQueue::start().expect("error while starting the geometry engine");
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(queue)
        .manage(PickedFile::default())
        .manage(PageReady::default())
        .setup(|app| {
            app.manage(Keeper::start(app.path().app_data_dir()?)?);
            window::show_without_page(app);
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                project::check_before_closing(window, api);
            }
        })
        .invoke_handler(tauri::generate_handler![
            benchmark::print_benchmark_result,
            benchmark::benchmark_mesh,
            project::watch_project,
            project::open_project,
            project::pick_project,
            project::save_project,
            project::save_project_as,
            project::would_lose_changes,
            project::abandoned_draft,
            project::discard_draft,
            project::close_without_saving,
            scene::open_parts,
            scene::edit_scene,
            scene::undo,
            scene::redo,
            scene::cancel_opening,
            scene::part_mesh,
            scene::preview_transform,
            window::show_window
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
