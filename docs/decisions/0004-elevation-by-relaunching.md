# 0004. Admin-only categories: relaunch the whole app elevated

- Status: accepted
- Date: 2026-12-02

## Context

Two catalog categories (`windows-temp`, `windows-update`) live in folders a standard user cannot
fully delete. PLAN.md step 4.6 offers two options: relaunch LimpaWin as administrator
(`ShellExecuteW` with the `runas` verb), or start an elevated helper only for that task.

## Decision

Relaunch the whole app as administrator. The decision follows the rule to pick the safest option
when in doubt:

- **One trust boundary.** A helper would need a channel (pipe, arguments or a file) that an
  elevated process trusts. Any other process of the user could write to it. Relaunching keeps a
  single process, and every deletion still goes through `safety.rs`, just as before.
- **No new binary** to sign, ship and keep in step with the main app.
- The elevated instance gets only fixed flags (`--dry-run` when the current one was forced into
  simulation). Arguments that would need quoting are refused, and no path or user input is
  passed.

Details:

- The app starts unelevated (`asInvoker`). `is_elevated` reads the process token once at
  startup.
- When not elevated, groups with admin-only categories show "Reopen as administrator". Those
  categories stay checkable but start unchecked, and the plan warns that protected files will be
  skipped (the cleaner reports them as access denied).
- When elevated, they start checked like any recommended category and the warning goes away.
- The relaunch is refused while a cleanup runs. After a successful UAC prompt the current
  instance exits, so two instances never clean at the same time. Declining UAC returns
  `cancelled` and nothing changes.

## Consequences

- The scan results are lost on relaunch; the user scans again in the elevated window.
- While elevated, the whole session has admin rights. The safety rules do not depend on the token,
  so the same paths stay protected (system folders, other users' profiles, secrets).
