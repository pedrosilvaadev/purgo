//! Benchmark for PLAN.md section 7: measure a 500k-file folder in under 8 s.
//!
//! Run with `cargo bench --bench dir_size`. Override the file count with
//! `LIMPAWIN_BENCH_FILES`. The fixture is built inside a TempDir and removed afterwards.

use std::fs;
use std::time::Instant;

use limpawin_lib::cancel::CancelToken;
use limpawin_lib::scanner::size::{dir_size, SizeOptions};
use rayon::prelude::*;

const FILES_PER_DIR: usize = 250;

fn main() {
    let total: usize = std::env::var("LIMPAWIN_BENCH_FILES")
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

    // Warm-up run so the timed run measures the walker, not a cold file system cache.
    let opts = SizeOptions::default();
    dir_size(tmp.path(), &opts, &CancelToken::new()).unwrap();

    let started = Instant::now();
    let result = dir_size(tmp.path(), &opts, &CancelToken::new()).unwrap();
    let elapsed = started.elapsed();
    println!(
        "dir_size: {} files, {} bytes in {:.2?} (target < 8 s)",
        result.files, result.bytes, elapsed
    );
    assert_eq!(result.files as usize, total);
}
