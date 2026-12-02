# 0005. Startup items: toggle through StartupApproved, scheduled tasks read-only

- Status: accepted
- Date: 2026-12-02

## Context

PLAN.md step 6.1 lists the `Run` keys, the Startup folders and scheduled tasks with a logon
trigger, and asks for a reversible "disable" that never deletes entries, "like Task Manager".

Task Manager disables `Run` and Startup folder entries by writing a 12-byte value under
`Explorer\StartupApproved` (first byte 3 = disabled, plus the time it was disabled). It does not
list or change scheduled tasks. A scheduled task can only be disabled by changing the task itself
(`schtasks /change /disable` or the Task Scheduler COM API), and most logon tasks belong to the
machine and need administrator rights.

## Decision

- `Run` keys and Startup folders are toggled only through their `StartupApproved` value. The
  entry (registry value, shortcut file) is never changed or deleted, so Task Manager and LimpaWin
  always agree and either can undo the other.
- Machine-wide entries (`HKLM` `Run`, the common Startup folder) can be toggled only when the app
  runs as administrator (ADR 0004); otherwise they are shown read-only.
- Scheduled tasks with a logon trigger are **listed read-only**, with their own enabled flag.
  Tasks under `\Microsoft\` are Windows' own and are left out, as Task Manager does. Changing a
  task modifies the task definition, which is not the reversible, side-channel change the step
  asks for; when in doubt, the safest option wins.
- Simulation mode applies: a toggle in dry-run checks the request and writes nothing.
- Tasks are read with `schtasks /query /xml ONE` (XML is the same in every Windows language)
  instead of the Task Scheduler COM API, which keeps the code free of `unsafe`.
- "Orphan" is only shown when certain: the command starts an absolute path, after expanding
  `%VAR%`, that does not exist. Shortcut targets are not resolved.

## Consequences

- Disabling a scheduled task still needs Task Scheduler. The screen says the item is read-only.
- `schtasks` output is decoded as UTF-8 with lossy replacement: a task name with characters
  outside the console code page can show a replacement character. Names are only displayed, never
  used to change anything.
