#[tauri::command]
fn print_benchmark_result(report: &str) {
    println!("{report}");
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![print_benchmark_result])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
