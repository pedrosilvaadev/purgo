# Security policy

Purgo deletes files, so the most serious bug it can have is **deleting something it should
not**. We treat those reports as security issues.

## What to report

- Any file or folder outside the cleaning categories that Purgo deleted or offered to delete.
- A protected folder (Documents, Desktop, `.ssh`, browser profiles, credentials…) reached by a
  scan or a clean.
- A deletion through a junction, symbolic link, network drive or UNC path.
- A way to make the app delete paths that did not come from a clean plan validated by the
  backend.
- Any network traffic other than the optional update check.

## How to report

Please **do not open a public issue**. Use GitHub's
[private vulnerability reporting](../../security/advisories/new) for this repository.

If you can, include:

- The Purgo version and the Windows version
- The category or screen you used
- The affected path (you can redact your user name)
- The relevant lines of `%LOCALAPPDATA%\Purgo\history.jsonl` (turn on the detailed log in
  Settings to record the paths of each cleanup)

We aim to acknowledge reports within 72 hours. Fixes for confirmed data-loss bugs ship as a
priority patch release.

## Supported versions

Only the latest released version receives fixes.
