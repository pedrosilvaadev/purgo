## What and why

<!-- Describe the change and the motivation. Link issues with Closes #123. -->

## Definition of done

- [ ] Acceptance criteria met
- [ ] `pnpm lint`, `pnpm typecheck` and `pnpm test` pass
- [ ] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass
- [ ] New strings added in both `pt-BR` and `en`
- [ ] No `unwrap()`/`expect()` in production Rust code
- [ ] Any new deletion path goes through `safety.rs`
- [ ] Docs updated if visible behavior changed
- [ ] PR title follows Conventional Commits
