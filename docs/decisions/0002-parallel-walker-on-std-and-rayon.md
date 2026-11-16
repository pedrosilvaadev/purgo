# 0002. Parallel directory walker on std::fs and rayon instead of jwalk

- Status: accepted
- Date: 2026-11-16

## Context

PLAN.md lists `jwalk` for parallel scanning. Measuring a folder needs every file's size and
attributes: the size for the total, and `FILE_ATTRIBUTE_REPARSE_POINT` so the scanner never
follows junctions, symbolic links or cloud placeholders (section 4, rule 2).

On Windows, `std::fs::read_dir` is built on `FindFirstFileW`/`FindNextFileW`, which already return
the size, timestamps and attributes of each entry. `std::fs::DirEntry::metadata()` reuses that
data without another system call. `jwalk::DirEntry::metadata()` instead calls
`std::fs::symlink_metadata(path)`, which opens every file a second time. For a 500k-file folder
that doubles the system calls, and with antivirus on-access scanning it costs much more than
that.

## Decision

Implement the walker in `scanner::size` with `std::fs::read_dir` and rayon: each directory is
read on one thread, and its subdirectories are processed in parallel with `par_iter`. Reparse
points are detected from the attributes `read_dir` already returns, and they are counted but
never entered.

## Consequences

- One fewer dependency, and no extra system call per file.
- Parallelism has the granularity of a directory. A single flat folder with a huge number of files
  is read by one thread, which is also true for jwalk.
- If profiling in step 7.2 shows the walker is the bottleneck, revisit this decision there.
