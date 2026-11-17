//! Fails when `src/lib/bindings.ts` is out of date with the Rust types.
//! Regenerate with `pnpm tauri dev` (debug builds export on startup) or
//! `LIMPAWIN_UPDATE_BINDINGS=1 cargo test --test bindings`.

use std::path::Path;

#[test]
fn typescript_bindings_are_up_to_date() {
    let committed = Path::new(env!("CARGO_MANIFEST_DIR")).join(limpawin_lib::BINDINGS_PATH);
    let fresh = tempfile::NamedTempFile::new().unwrap();
    limpawin_lib::specta_builder()
        .export(limpawin_lib::bindings_exporter(), fresh.path())
        .unwrap();
    let fresh_text = std::fs::read_to_string(fresh.path()).unwrap();

    if std::env::var_os("LIMPAWIN_UPDATE_BINDINGS").is_some() {
        std::fs::write(&committed, &fresh_text).unwrap();
        return;
    }
    let committed_text = std::fs::read_to_string(&committed).unwrap_or_default();
    assert!(
        committed_text.replace("\r\n", "\n") == fresh_text.replace("\r\n", "\n"),
        "src/lib/bindings.ts is stale: run LIMPAWIN_UPDATE_BINDINGS=1 cargo test --test bindings"
    );
}
