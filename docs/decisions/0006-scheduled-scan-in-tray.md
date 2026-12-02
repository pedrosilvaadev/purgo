# 0006. Scheduled scan runs inside the app, from the tray

- Status: accepted
- Date: 2026-12-02

## Context

PLAN.md step 6.2 asks for a tray icon, an optional weekly or monthly scan that only notifies, and
an "auto clean" (off by default) limited to the categories marked `autoSafe`. A schedule can run
in two places: inside LimpaWin while it is open, or from Windows (a scheduled task or a startup
entry that launches the app in the background).

## Decision

- The schedule runs **inside the app**. LimpaWin creates no scheduled task and no startup entry:
  it does not add to the startup items that channel 9 helps users trim, and nothing keeps
  running after the user quits.
- While a schedule is on, closing the window hides it to the tray instead of quitting, so the
  scan can run. The tray menu has Open, Scan now and Quit. With the schedule off, closing quits
  as before.
- Turning the schedule on starts the clock: the first scan runs one period later, not at once.
  The time of the last run is bookkeeping, kept in localStorage, not in `settings.json`.
- The scheduled scan uses the same command as Smart Scan. A scan or cleanup the user started
  wins: a scheduled run that finds the app busy waits for the next hourly check.
- Auto clean builds and runs an ordinary clean plan with only the `autoSafe` categories that have
  something to delete, no owning app running and no admin rights needed (unless the app already
  has them). The plan goes through `safety.rs`, follows simulation mode and is recorded in the
  history, exactly like a cleanup started by hand. The backend drops auto clean when the schedule
  is off.
- A scan that finds less than 100 MB does not notify.
- The tray and its menu are created from the frontend, so their labels follow the language.

## Consequences

- With LimpaWin closed (not in the tray), no scheduled scan happens. The settings screen says so.
- Notifications need Windows' permission; when it is refused, the scan still runs silently.
