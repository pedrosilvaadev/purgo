# Contributing to Purgo

Thanks for helping! This guide covers the development setup, the commit convention and how to
add a new cleaning category.

## Setup

1. Install the requirements listed in the [README](README.md#build-from-source).
2. Clone the repository and run:

   ```powershell
   pnpm install      # also installs the git hooks (lefthook)
   pnpm tauri dev
   ```

## Checks

Run these before opening a pull request. CI runs the same ones.

```powershell
pnpm lint
pnpm typecheck
pnpm test
cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## End-to-end tests

`e2e/` drives the real app with WebdriverIO and
[tauri-driver](https://v2.tauri.app/develop/tests/webdriver/). The test builds a fake Windows
profile in a temporary folder, starts Purgo with `--dry-run` and the profile variables pointing
there, and walks through scan, selection, confirmation and report. It never touches your own
files, and it checks that every fake file is still there at the end.

```powershell
cargo install tauri-driver --locked   # once
pnpm e2e:build                        # debug build of the app (rebuild after changing src or src-tauri)
pnpm e2e
```

The matching `msedgedriver` is downloaded by the test for the version of your WebView2 Runtime.
CI runs the same steps in the `e2e` job.

## Safety rules

- Every deletion must go through `src-tauri/src/safety.rs`. CI fails if `std::fs::remove_*` or
  `trash::` appears in any file other than `safety.rs` and `cleaner.rs`.
- Tests that delete files must use `tempfile::TempDir` (Rust) or mocks (frontend). Never point a
  test at real user folders.
- When a requirement is ambiguous, choose the option that deletes less and record the decision
  in `docs/decisions/NNNN-title.md`.

## Commit messages

We use [Conventional Commits](https://www.conventionalcommits.org/), enforced by commitlint:

```
type(scope): imperative description in lower case
```

- **Types:** `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`,
  `revert`.
- **Scopes:** `repo`, `ui`, `scanner`, `cleaner`, `safety`, `categories`, `i18n`, `tray`,
  `startup`, `duplicates`, `spacelens`, `settings`, `history`, `release`, `deps`, `ci`, `docs`.
- **Breaking changes:** `feat(scanner)!: ...` plus a `BREAKING CHANGE: ...` footer.
- Use the body to explain _why_, and the footer for `Closes #123` or `Refs #123`.

Pull requests are squash-merged, so the PR title must follow the same format. release-please
generates the changelog, so do not edit `CHANGELOG.md` by hand.

Branch names: `feat/<short>`, `fix/<short>`, `docs/<short>`, `chore/<short>`.

## Adding a cleaning category

Categories live in `src-tauri/src/categories/catalog.json`. The full guide, with every field,
the path rules and an example, is [docs/categories.md](docs/categories.md). In short:

1. Add an entry with `id`, `group`, `nameKey`, `paths`, `mode`, `defaultChecked`,
   `requiresAdmin`, `processNames`, `autoSafe` and `risk` (`safe`, `caution` or `advanced`; see
   [ADR 0008](docs/decisions/0008-scan-levels-and-risk.md)).
2. Add the `nameKey` (and the `noteKey`, if any) to both `src/i18n/pt-BR.json` and
   `src/i18n/en.json`.
3. Only target caches or temporary data. Set `autoSafe: true` only if the app rebuilds the data
   by itself.
4. Update the category count in `src-tauri/tests/categories.rs` and accept the new path
   snapshot with `cargo insta review`.
5. Run `cargo test`. The test suite validates the catalog.

You can also propose a category with the
[new category issue template](.github/ISSUE_TEMPLATE/category.yml).

## Documentation

- [docs/faq.md](docs/faq.md) answers user questions. Update it when visible behavior changes.
- Record non-obvious decisions as an ADR in [docs/decisions](docs/decisions).
- Docs are written in English and formatted with Prettier (`npx prettier --write <file>`).

## Definition of done

- [ ] Acceptance criteria met
- [ ] Lint, typecheck, `clippy -D warnings` and tests pass
- [ ] New strings added in both languages
- [ ] No `unwrap()`/`expect()` in production Rust code (tests only)
- [ ] Docs updated if visible behavior changed
- [ ] Conventional commit message
