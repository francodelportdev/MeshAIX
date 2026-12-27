use meshaix_geometry::{encode_maix, unit_cube};
use tauri::ipc::Response;

#[tauri::command]
fn print_benchmark_result(report: &str) {
    println!("{report}");
}

#[tauri::command]
fn cube_mesh() -> Result<Response, String> {
    let bytes = encode_maix(&unit_cube()).map_err(|error| error.to_string())?;
    Ok(Response::new(bytes))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![print_benchmark_result, cube_mesh])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
