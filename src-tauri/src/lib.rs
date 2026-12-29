mod benchmark;

use std::error::Error;

use meshaix_geometry::{build_solid, encode_maix, flat_shaded_mesh, parse_shape};
use tauri::async_runtime::spawn_blocking;
use tauri::ipc::Response;

fn build_shape_mesh(recipe: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let solid = build_solid(&parse_shape(recipe)?)?;
    Ok(encode_maix(&flat_shaded_mesh(&solid))?)
}

#[tauri::command]
async fn shape_mesh(recipe: String) -> Result<Response, String> {
    // The engine may take seconds, so it must not run on the thread that draws the window.
    let bytes =
        spawn_blocking(move || build_shape_mesh(&recipe).map_err(|error| error.to_string()))
            .await
            .map_err(|error| error.to_string())??;
    Ok(Response::new(bytes))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            benchmark::print_benchmark_result,
            benchmark::benchmark_mesh,
            shape_mesh
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
