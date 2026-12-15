//! Read-only developer tool: measures a folder with the production walker and prints the time.
//! Set `PURGO_IO_THREADS` to compare I/O pool sizes (see ADR 0011). It never deletes anything.
//!
//! cargo run --release --example measure_dir -- C:\Users\me

use std::time::Instant;

use purgo_lib::cancel::CancelToken;
use purgo_lib::scanner::size::{dir_size, io_threads, SizeOptions};

fn main() -> anyhow::Result<()> {
    let path = std::env::args()
        .nth(1)
        .ok_or_else(|| anyhow::anyhow!("usage: measure_dir <folder>"))?;
    let started = Instant::now();
    let r = dir_size(
        std::path::Path::new(&path),
        &SizeOptions::default(),
        &CancelToken::new(),
    )?;
    println!(
        "{} threads: {} files, {:.2} GB, {} errors, {} reparse points in {:.2?}",
        io_threads(),
        r.files,
        r.bytes as f64 / 1_073_741_824.0,
        r.errors,
        r.reparse_points,
        started.elapsed()
    );
    Ok(())
}
