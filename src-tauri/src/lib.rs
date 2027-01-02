mod crash;
mod ending;
mod failure;
mod keeper;
mod project;
mod scene;
#[cfg(test)]
mod tests;
mod window;

use std::sync::Arc;

use crash::CrashRecord;
use ending::Ending;
use keeper::Keeper;
use meshaix_scene::SceneQueue;
use project::PickedFile;
use tauri::{App, Manager, RunEvent, WindowEvent};
use window::PageReady;

/// Opens the app, and returns when it closes.
pub fn run() {
    let queue = SceneQueue::start().expect("error while starting the geometry engine");
    let app = tauri::Builder::default()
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
            project::watch_project,
            project::open_project,
            project::pick_project,
            project::save_project,
            project::save_project_as,
            project::would_lose_changes,
            project::abandoned_draft,
            project::discard_draft,
            project::close_without_saving,
            scene::watch_scene,
            scene::open_parts,
            scene::edit_scene,
            scene::undo,
            scene::redo,
            scene::cancel_opening,
            scene::part_mesh,
            scene::preview_transform,
            window::show_window
        ])
        .build(tauri::generate_context!())
        .expect("error while starting tauri application");
    let ending = Ending::new(app.handle().clone(), start_crash_record(&app));
    #[cfg(unix)]
    ending::follow_signals(app.handle());
    #[cfg(target_os = "linux")]
    ending::follow_display(&ending);
    app.run(move |_, event| {
        if let RunEvent::Exit = event {
            ending.finish();
        }
    });
}

/// Without the record the app still works, so a problem with it does not stop the app.
fn start_crash_record(app: &App) -> Option<Arc<CrashRecord>> {
    let folder = app.path().app_data_dir();
    let record = folder.and_then(|folder| Ok(CrashRecord::start(&folder.join("crashes"))?));
    record
        .inspect_err(|error| eprintln!("could not start the crash record: {error}"))
        .ok()
}
