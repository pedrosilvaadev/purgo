//! Benchmark for PLAN.md section 7: measure a 500k-file folder in under 8 s.
//!
//! Run with `cargo bench --bench dir_size`. Override the file count with `PURGO_BENCH_FILES` and
//! the walker's thread count with `PURGO_IO_THREADS`. The fixture is built inside a TempDir and
//! removed afterwards. Reports the first run right after creating the tree, the warm run, and the
//! time a scan takes to stop after `cancel()` (target < 1 s).

use std::fs;
use std::time::{Duration, Instant};

use purgo_lib::cancel::CancelToken;
use purgo_lib::scanner::size::{dir_size, io_threads, SizeOptions};
use rayon::prelude::*;

const FILES_PER_DIR: usize = 250;

fn main() {
    let total: usize = std::env::var("PURGO_BENCH_FILES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(500_000);
    let dirs = total.div_ceil(FILES_PER_DIR);
    let tmp = tempfile::TempDir::new().unwrap();

    let started = Instant::now();
    (0..dirs).into_par_iter().for_each(|d| {
        // Two levels of nesting so the walker has real depth to parallelize.
        let dir = tmp
            .path()
            .join(format!("{:03}", d % 100))
            .join(format!("{d}"));
        fs::create_dir_all(&dir).unwrap();
        for f in 0..FILES_PER_DIR.min(total - d * FILES_PER_DIR) {
            fs::write(dir.join(format!("{f}.bin")), [0u8; 64]).unwrap();
        }
    });
    println!("fixture: {total} files in {:.1?}", started.elapsed());

    println!("io threads: {}", io_threads());

    // First run right after creating the tree: the file system cache is not guaranteed warm.
    let opts = SizeOptions::default();
    let started = Instant::now();
    dir_size(tmp.path(), &opts, &CancelToken::new()).unwrap();
    println!("dir_size (first run): {:.2?}", started.elapsed());

    let started = Instant::now();
    let result = dir_size(tmp.path(), &opts, &CancelToken::new()).unwrap();
    let elapsed = started.elapsed();
    println!(
        "dir_size: {} files, {} bytes in {:.2?} (target < 8 s)",
        result.files, result.bytes, elapsed
    );
    assert_eq!(result.files as usize, total);

    // Cancellation latency: cancel in the middle of a scan and time how long it takes to stop.
    let cancel = CancelToken::new();
    let canceller = cancel.clone();
    let cancelled_at = std::thread::spawn(move || {
        std::thread::sleep(elapsed / 4);
        let at = Instant::now();
        canceller.cancel();
        at
    });
    let outcome = dir_size(tmp.path(), &opts, &cancel);
    let latency = Instant::now().saturating_duration_since(cancelled_at.join().unwrap());
    println!(
        "cancel: {:?} stopped {latency:.2?} after cancel() (target < 1 s)",
        outcome.map(|_| "finished").map_err(|e| e.to_string())
    );
    assert!(latency < Duration::from_secs(1));
}
