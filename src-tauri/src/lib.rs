use std::error::Error;

use meshaix_geometry::{BooleanBackend, ManifoldBackend, cuboid, encode_maix, flat_shaded_mesh};
use tauri::ipc::Response;

#[tauri::command]
fn print_benchmark_result(report: &str) {
    println!("{report}");
}

fn build_cut_cube() -> Result<Vec<u8>, Box<dyn Error>> {
    let cube = cuboid([1.0; 3]);
    let hole = cuboid([0.5, 0.5, 2.0]);
    let solid = ManifoldBackend.subtract(&cube, &hole)?;
    Ok(encode_maix(&flat_shaded_mesh(&solid))?)
}

#[tauri::command]
fn cut_cube_mesh() -> Result<Response, String> {
    build_cut_cube()
        .map(Response::new)
        .map_err(|error| error.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            print_benchmark_result,
            cut_cube_mesh
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
