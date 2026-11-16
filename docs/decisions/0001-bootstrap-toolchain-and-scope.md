# 0001. Bootstrap toolchain versions and missing prototype

- Status: accepted
- Date: 2026-11-16

## Context

PLAN.md lists TypeScript 5 and pnpm 9+. `create-tauri-app` generated the project with the
versions current at bootstrap time: TypeScript 6.0, Vite 8 and pnpm 10, with ESLint 10 and
typescript-eslint 8 alongside. Step 1.3 also asks to move `prototype/LimpaWin.ps1` and
`prototype/LimpaWin.bat` into the repository, but those files were not present on the machine
where the repository was created.

## Decision

- Keep the generated, newer versions: TypeScript 6 is a superset of the strict settings the plan
  requires (`strict`, `noUncheckedIndexedAccess`, `exactOptionalPropertyTypes`), and pnpm 10
  satisfies "pnpm 9+". `package.json` pins `packageManager` so CI uses the same pnpm.
- Use Rust edition 2021 as the plan requires, even though the template defaulted to 2024.
- Do not invent a prototype. `prototype/README.md` documents its intended role, and the files
  will be added when they are available. Until then, the category catalog follows section 5 of
  PLAN.md and the safety rules in section 4, which take precedence over any prototype behavior.

## Consequences

- Contributors need TypeScript 6-compatible tooling. If a required plugin turns out to be
  incompatible, pin the older version and record it in a new ADR.
- Category behavior is specified only by PLAN.md and the test suite until the prototype is added.
