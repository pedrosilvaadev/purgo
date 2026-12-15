# Performance

Results for the non-functional targets in PLAN.md section 7, measured on 2026-12-15 for step 7.2.

## Machine

| Item    | Value                                             |
| ------- | ------------------------------------------------- |
| CPU     | AMD Ryzen 5 6600H, 6 cores / 12 logical           |
| RAM     | 15.2 GB                                           |
| Disk    | SK hynix BC901 512 GB, NVMe SSD (system drive)    |
| Windows | 11 Home Single Language, build 26300              |
| Build   | release profile, Rust stable, Windows Defender on |

## Method

- **500k-file folder**: `cd src-tauri && cargo bench --bench dir_size` builds 500,000 files
  (32 MB) in a temp folder and times `dir_size` right after creation and again once warm. The same
  bench also cancels a running scan and times how long it takes to stop.
- **Real profile**: `cargo run --release --example measure_dir -- C:\Users\<me>` times the
  production walker on a real tree (2.5M files, 156 GB). `--example scan_profile` runs the Smart
  Scan categories (Complete level) on the real profile. Both are read-only.
- **Thread count**: `PURGO_IO_THREADS=<n>` sets the size of the directory walk pool (ADR 0011).
  `12` equals the logical core count, so it behaves like the old global-pool walker.
- **RAM**: launched the release `purgo.exe`, waited 20 s with the main window open and idle, then
  read the working set of `purgo.exe` and its `msedgewebview2.exe` children with
  `Win32_PerfFormattedData_PerfProc_Process` (`WorkingSetPrivate` is the "Memory" column of Task
  Manager). The app was stopped by its process id.
- **Installer**: `pnpm tauri build` output sizes.

All timings are warm unless a row says otherwise. A cold cache cannot be recreated reliably
without flushing the standby list or rebooting, which was not done.

## Results

### Directory walk (warm cache)

500k files, 32 MB, synthetic tree (bench):

| Run                           | Threads |   Time |
| ----------------------------- | ------: | -----: |
| Right after creating the tree |      12 | 161 ms |
| Warm                          |      12 | 103 ms |
| Right after creating the tree |      48 |  96 ms |
| Warm                          |      48 | 114 ms |

Real profile, 2,497,759 files / 156 GB, 1,791 reparse points counted and not entered. The table
shows how many runs were made per thread count; runs of the same count were within 0.3 s:

| Threads | Time (s)             |
| ------: | -------------------- |
|       6 | 11.6 - 11.7 (2 runs) |
|      12 | 8.0 - 8.1 (3 runs)   |
|      24 | 7.8 (2 runs)         |
|      48 | 7.8 - 8.0 (2 runs)   |
|      96 | 8.2 - 8.3 (2 runs)   |

Smart Scan categories on the real profile (10 GB, 86,547 files, 3 runs each):

| Threads | Time (ms) |
| ------: | --------- |
|       6 | 453 - 492 |
|      12 | 339 - 373 |
|      24 | 311 - 350 |
|      48 | 316 - 330 |
|      96 | 332 - 370 |

Reading: with a warm cache the walk is CPU-bound. Going from 12 to 48 threads changes the result by
at most about 3% on the large tree and 5 to 10% on the categories, which is close to the noise.
Fewer threads than cores is clearly slower. Beyond 48 there is no gain.

### Cold cache

The first run of the 2.5M-file tree, whose metadata was not in the cache, took **199 s** with
12 threads (about 12,500 files/s, against about 310,000 files/s warm), so a cold walk is bound by disk
latency, not by CPU. The earlier measurement on the same profile was 402 s. These two numbers are not
comparable with each other (different cache state) and **a cold run with a larger pool was not
measured**, so the benefit of the dedicated pool on a cold cache is a hypothesis, not a result.

### Targets

| Target (section 7)                  | Result                                                                                                                | Status                                              |
| ----------------------------------- | --------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------- |
| Smart Scan < 30 s, ~1M files on SSD | Categories on the real profile: 0.3 s warm. Full 2.5M-file walk: 7.9 s warm, 199 s cold (single run)                  | Met warm; cold not met for a full walk              |
| Measure 25 GB / 500k files < 8 s    | 103-114 ms warm, 96-161 ms on the first run after creation                                                            | Met (about 70x margin)                              |
| Cancel any scan in < 1 s            | 1.25 ms and 18.5 ms after `cancel()` (bench, 500k files); also an integration test                                    | Met for scans; cleanup cancel not measured          |
| Idle RAM < 120 MB                   | 97.4 MB private working set (purgo 5.2 + 6 WebView2 processes 92.2). Total working set including shared pages: 434 MB | Met by the Task Manager definition; margin is small |
| Installer < 15 MB                   | NSIS 2.42 MiB, MSI 3.28 MiB, `purgo.exe` 6.4 MB                                                                       | Met                                                 |
| UI frames < 100 ms during a scan    | Not measured. Scans run in Rust off the main thread                                                                   | Not measured                                        |

Notes on the Smart Scan row: the 30 s target was met by a large margin on the warm path. Smart Scan
only visits known junk locations (86k files here), so the cold cost is a small fraction of the
full-profile walk, but it was not measured cold either.

## What was not measured

- A cold-cache scan with different pool sizes (needs a standby list flush or a reboot).
- Time for a cleanup to stop after cancel (only scans were timed).
- UI frame times while scanning.
- The installer from CI: `pnpm tauri build` was run locally; it finished both bundles and then
  stopped on the updater signature step because `TAURI_SIGNING_PRIVATE_KEY` is not set locally.
  The release workflow uploads the same files, whose sizes can be read from the run artifacts.
- Other disks (HDD, SATA SSD) or machines with fewer cores.

## Changes made for this step

- Directory walk runs in a dedicated rayon pool, see ADR 0011.
- `PURGO_IO_THREADS` and the `measure_dir` example make the pool size reproducible to measure.
- The bench reports the first run, the warm run and the cancel latency.
