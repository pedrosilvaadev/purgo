//! Read-only developer tool: scans the real profile of the current user and prints what each
//! category would recover. It never deletes anything.
//!
//! cargo run --release --example scan_profile

use std::time::Instant;

use purgo_lib::cancel::CancelToken;
use purgo_lib::categories::expand::EnvVars;
use purgo_lib::categories::{Catalog, ScanLevel};
use purgo_lib::processes::ProcessSnapshot;
use purgo_lib::recycle_bin::SystemRecycleBin;
use purgo_lib::scanner::categories::scan_categories;

fn main() -> anyhow::Result<()> {
    let env =
        EnvVars::from_process().ok_or_else(|| anyhow::anyhow!("missing profile variables"))?;
    let catalog = Catalog::embedded();
    let started = Instant::now();
    let results = scan_categories(
        &catalog,
        ScanLevel::Complete,
        &env,
        &SystemRecycleBin,
        &ProcessSnapshot::capture(),
        &CancelToken::new(),
        &|_| {},
    )?;
    let elapsed = started.elapsed();

    let mut total = 0;
    for r in &results {
        total += r.bytes;
        let flag = match (&r.blocked_by_process, r.requires_admin) {
            (Some(p), _) => format!("  [{p} running]"),
            (None, true) => "  [admin]".to_string(),
            _ => String::new(),
        };
        println!(
            "{:>10.1} MB  {:>8} files  {}{}{}",
            r.bytes as f64 / 1_048_576.0,
            r.files,
            if r.default_checked { "[x] " } else { "[ ] " },
            r.id,
            flag
        );
    }
    println!(
        "total {:.2} GB in {elapsed:.2?}",
        total as f64 / 1_073_741_824.0
    );
    Ok(())
}
