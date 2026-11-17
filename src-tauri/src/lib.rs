#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

pub mod cancel;
pub mod categories;
pub mod cleaner;
pub mod commands;
pub mod plan;
pub mod processes;
pub mod recycle_bin;
pub mod safety;
pub mod scanner;

use commands::AppState;

/// Path of the generated TypeScript bindings, relative to `src-tauri/`.
pub const BINDINGS_PATH: &str = "../src/lib/bindings.ts";

/// Commands and types shared with the frontend. The same builder registers the commands at
/// runtime and generates `src/lib/bindings.ts`, so both sides cannot drift apart.
pub fn specta_builder() -> tauri_specta::Builder<tauri::Wry> {
    tauri_specta::Builder::<tauri::Wry>::new()
        .commands(tauri_specta::collect_commands![
            commands::scan::scan_categories,
            commands::scan::cancel_scan,
            commands::clean::build_clean_plan,
            commands::clean::execute_clean_plan,
            commands::clean::cancel_clean,
        ])
        .typ::<scanner::categories::ScanProgress>()
        .typ::<commands::scan::ScanDone>()
        .typ::<cleaner::CleanProgress>()
        .constant("SCAN_PROGRESS_EVENT", commands::scan::PROGRESS_EVENT)
        .constant("SCAN_DONE_EVENT", commands::scan::DONE_EVENT)
        .constant(
            "CLEAN_PROGRESS_EVENT",
            commands::clean::CLEAN_PROGRESS_EVENT,
        )
}

/// TypeScript exporter settings used both at startup (debug) and by the bindings test.
pub fn bindings_exporter() -> specta_typescript::Typescript {
    specta_typescript::Typescript::default().header("// @ts-nocheck\n/* eslint-disable */")
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = specta_builder();

    #[cfg(debug_assertions)]
    if let Err(err) = builder.export(bindings_exporter(), BINDINGS_PATH) {
        eprintln!("failed to export TypeScript bindings: {err}");
    }

    let catalog = categories::Catalog::embedded();
    for error in &catalog.errors {
        eprintln!("{error}");
    }

    let result = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(AppState::new(catalog, false))
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app);
            Ok(())
        })
        .run(tauri::generate_context!());

    if let Err(err) = result {
        eprintln!("LimpaWin failed to start: {err}");
        std::process::exit(1);
    }
}
