# 0008. Scan levels and risk badges are metadata, not permissions

- Status: accepted
- Date: 2026-12-03

## Context

PLAN.md step 8.6 asks for a way to scan only the safest categories and to warn about the
dangerous ones. The catalog already has flags (`autoSafe`, `requiresAdmin`, `mode: command`), but
none says how much care a category deserves, and the Smart Scan always scanned everything.

## Decision

- Every catalog category has a required `risk`: `safe`, `caution` or `advanced`.
  - `safe`: caches the owning app rebuilds (temporary files, shader and internet caches, package
    caches, editors, browsers).
  - `caution`: crash dumps, WER, thumbnails, nuget, gradle, `.cache`, chat apps, Recycle Bin.
  - `advanced`: anything that needs administrator rights or runs a command (Windows Update,
    Windows Temp, Docker).
- The catalog validator enforces the links with the other flags: `requiresAdmin` or
  `mode: command` implies `advanced`, and `autoSafe` implies `safe`, so the scheduled auto clean
  (ADR 0006) can never reach a `caution` or `advanced` category. Chat apps were `autoSafe` and
  moved to `caution`, so they lost `autoSafe`: auto clean no longer touches them.
- The scan level `simple | medium | complete` (default `simple`) chooses which risks are scanned:
  safe, safe plus caution, everything. `scan_categories` takes the level and skips the rest, so
  progress and totals only count what was scanned. The level is picked in the Smart Scan hero,
  starting from the `scanLevel` setting (older settings files without it load as `simple`).
- The scheduled scan always uses `simple`: it only notifies and auto cleans, and both stay within
  the safe categories.
- The UI shows a badge per category (icon, text and color, never color alone). `risk` is also in
  each plan item, so the confirmation dialog shows a badge per row and a prominent warning when
  an `advanced` item is selected. Items the user picked by hand (large files, duplicates,
  node_modules) have no category, so their `risk` is `null` and they show no badge.
- `advanced` categories are never checked by default, even when the app is elevated.

## Consequences

- The level and the risk only decide what is scanned and how it is presented. They do not touch
  the `Authorizer` (ADR 0003): the "complete" level scans more, but every path of the resulting
  plan still goes through the same `safety.rs` rules, and nothing is deleted without the
  confirmation step.
- A new category must declare a `risk`; a catalog entry without one is rejected and reported like
  any other invalid entry.
- Changing a category's risk is a catalog edit, not a code change.
