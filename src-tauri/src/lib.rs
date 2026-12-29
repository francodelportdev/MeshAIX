mod benchmark;
mod scene;

use scene::SceneState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(SceneState::default())
        .invoke_handler(tauri::generate_handler![
            benchmark::print_benchmark_result,
            benchmark::benchmark_mesh,
            scene::open_parts,
            scene::set_parts,
            scene::part_mesh
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
