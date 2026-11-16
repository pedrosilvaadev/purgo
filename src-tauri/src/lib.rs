#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .run(tauri::generate_context!());

    if let Err(err) = result {
        eprintln!("LimpaWin failed to start: {err}");
        std::process::exit(1);
    }
}
