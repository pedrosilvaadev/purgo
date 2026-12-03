#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

pub mod cancel;
pub mod categories;
pub mod cleaner;
pub mod commands;
pub mod disk;
pub mod elevation;
pub mod history;
pub mod migration;
pub mod plan;
pub mod processes;
pub mod progress;
pub mod recycle_bin;
pub mod safety;
pub mod scanner;
pub mod settings;
pub mod startup;

use commands::{AppState, DryRunState};

/// Path of the generated TypeScript bindings, relative to `src-tauri/`.
pub const BINDINGS_PATH: &str = "../src/lib/bindings.ts";

/// Commands and types shared with the frontend. The same builder registers the commands at
/// runtime and generates `src/lib/bindings.ts`, so both sides cannot drift apart.
pub fn specta_builder() -> tauri_specta::Builder<tauri::Wry> {
    tauri_specta::Builder::<tauri::Wry>::new()
        .commands(tauri_specta::collect_commands![
            commands::scan::scan_categories,
            commands::scan::cancel_scan,
            commands::scan::list_category_children,
            commands::scan::find_large_files,
            commands::scan::find_node_modules,
            commands::scan::find_duplicates,
            commands::scan::build_tree,
            commands::clean::build_clean_plan,
            commands::clean::execute_clean_plan,
            commands::clean::cancel_clean,
            commands::clean::get_dry_run,
            commands::clean::set_dry_run,
            commands::history::get_history,
            commands::disk::get_disk_usage,
            commands::disk::get_recycle_bin,
            commands::startup::list_startup_items,
            commands::startup::set_startup_enabled,
            commands::settings::get_settings,
            commands::settings::update_settings,
            commands::settings::reset_settings,
            commands::elevation::quit_app,
            commands::elevation::is_elevated,
            commands::elevation::relaunch_as_admin,
        ])
        .typ::<scanner::categories::ScanProgress>()
        .typ::<commands::scan::ScanDone>()
        .typ::<scanner::large_files::LargeFilesProgress>()
        .typ::<scanner::node_modules::NodeModulesProgress>()
        .typ::<scanner::duplicates::DuplicatesProgress>()
        .typ::<cleaner::CleanProgress>()
        .constant("SCAN_PROGRESS_EVENT", commands::scan::PROGRESS_EVENT)
        .constant("SCAN_DONE_EVENT", commands::scan::DONE_EVENT)
        .constant(
            "LARGE_FILES_PROGRESS_EVENT",
            commands::scan::LARGE_FILES_PROGRESS_EVENT,
        )
        .constant(
            "NODE_MODULES_PROGRESS_EVENT",
            commands::scan::NODE_MODULES_PROGRESS_EVENT,
        )
        .constant(
            "DUPLICATES_PROGRESS_EVENT",
            commands::scan::DUPLICATES_PROGRESS_EVENT,
        )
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

    // Before AppState loads settings and history from the new folders (PLAN.md step 8.4).
    if let Some(env) = categories::expand::EnvVars::from_process() {
        migration::migrate_data_folders(&env);
    }

    let result = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_cli::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(AppState::new(catalog, DryRunState::default()))
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app);
            if dry_run_flag(app) {
                let state = tauri::Manager::state::<AppState>(app);
                let mut dry_run = state
                    .dry_run
                    .lock()
                    .map_err(|e| std::io::Error::other(e.to_string()))?;
                *dry_run = DryRunState::forced();
            }
            Ok(())
        })
        .run(tauri::generate_context!());

    if let Err(err) = result {
        eprintln!("Purgo failed to start: {err}");
        std::process::exit(1);
    }
}

/// Whether the app was started with `--dry-run` (PLAN.md section 4, rule 10).
fn dry_run_flag(app: &tauri::App) -> bool {
    use tauri_plugin_cli::CliExt;

    match app.cli().matches() {
        Ok(matches) => matches
            .args
            .get("dry-run")
            .is_some_and(|arg| arg.occurrences > 0),
        Err(err) => {
            eprintln!("cannot read command-line arguments: {err}");
            false
        }
    }
}
