# 0011. Dedicated I/O thread pool for directory walks

- Status: accepted
- Date: 2026-12-15

## Context

ADR 0002 walks directories with `std::fs::read_dir` and the global rayon pool, which has one thread
per logical core. Enumerating a directory blocks on the disk. With a warm file system cache this
is CPU-bound and the pool size barely matters. With a cold cache the walk is latency-bound: a real
profile of about 2.5M files takes about 8 s warm and 199 s to 402 s cold, and a pool sized for the
CPU keeps only as many requests in flight as there are cores, far below what an NVMe SSD can serve.

The walker already takes the size and attributes from `DirEntry::metadata()` (no extra system
call on Windows) and detects reparse points from those attributes, so there is no syscall left
to remove per entry.

## Decision

`scanner::size::dir_size` runs its walk inside a dedicated rayon pool (`purgo-io-N`) with
4 threads per logical core, capped at 128. `PURGO_IO_THREADS` overrides the size so benchmarks can
compare values. If the pool cannot be built, the walk falls back to the global pool. Reparse points
are still counted and never entered, and cancellation is still checked before every directory.

Calling `dir_size` from any rayon worker is safe. From a global-pool worker, `install` blocks that
worker, which keeps stealing global jobs while it waits. From an I/O pool worker (a nested call, for
example the disk map measuring a leaf folder) `install` runs the closure inline. Neither case can
deadlock because the I/O pool never waits for a global-pool job.

## Evidence and its limits

Measured on a 6-core / 12-thread Ryzen with an NVMe SSD (details in `docs/performance.md`):

- Warm cache: 12 threads (the old behaviour) and 48 threads are within noise on a 2.5M-file tree
  (8.0 s against 7.9 s) and on 500k files (about 100 ms). Fewer threads than cores is slower (6
  threads: 11.6 s). Smart Scan categories improve about 5 to 10% from 12 to 48 threads. More than 48
  threads gives nothing.
- Cold cache: a single 12-thread run took 199 s. A cold run with a larger pool could not be made
  without flushing the OS cache, so **the cold-cache benefit is not demonstrated**.

The pool is kept because the cost is small (about 40 lines, no warm-cache regression, idle threads
cost only address space) and the cold walk is demonstrably latency-bound, so more requests in flight
is the expected fix. If a cold-cache measurement on a real machine shows no gain, remove the pool
and go back to the global pool: only `io_pool()` and the `install` call in `dir_size` are involved.

## Consequences

- More directory reads are in flight at once on cold caches. Idle threads cost only stack
  address space.
- Other walkers (disk map, large files, node_modules, duplicates) keep the global pool, except
  that the disk map measures its leaf folders through `dir_size`.
- A scan started from a global-pool worker (the category scan) blocks that worker while the I/O
  pool does the walk. There are only as many blocked workers as categories being measured at once.
- The pool size is read once, on first use; `PURGO_IO_THREADS` set later has no effect.
