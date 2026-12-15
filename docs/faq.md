# Frequently asked questions

## Is Purgo safe?

It is built to be careful, but it deletes files, so nothing is risk-free.

- Purgo can only delete inside a short list of allowed folders (your profile, AppData, Temp,
  Windows Temp and the Windows Update download cache).
- Protected folders are always refused: Documents, Desktop, Pictures, Videos, Music, OneDrive,
  `.ssh`, `.gnupg`, `.aws`, `.azure`, `.kube`, Windows credential stores and browser profile
  data. Browser cleaning only touches cache folders.
- Symbolic links, junctions, network drives and UNC paths are refused.
- Every deletion goes through one module, `safety.rs`, and the interface never sends free paths
  to delete. See [ADR 0003](decisions/0003-safety-authorization-rules.md).
- A scan never deletes anything. You review the list, and a summary shows what goes and where it
  goes before anything happens.
- Large files and duplicates go to the Recycle Bin by default.

To be extra careful, start with [simulation mode](#what-does-simulation-mode-do) and keep
backups of what matters. If Purgo ever deletes something it should not, please report it
privately (see [SECURITY.md](../SECURITY.md)).

## Why are caches deleted permanently and not sent to the Recycle Bin?

Moving a cache to the Recycle Bin does not free the space: the files stay on the same disk until
you empty the bin. Caches are also data the apps rebuild by themselves, so there is nothing to
restore. Cleaning them permanently is the only way to get the space back right away.

Files that are yours are different. Large files and duplicates go to the Recycle Bin by
default. `node_modules` folders are deleted permanently, because you can bring them back with
your package manager (`pnpm install`, `npm install`).

The destination is always shown in the summary before you confirm. Permanent deletion needs you
to hold the button for 1.5 seconds. A single click does nothing.

## What does simulation mode do?

It runs everything except the deletion. You scan, select, confirm and get a report, but no file
is removed and the report says "simulation".

Turn it on in Settings, or start the app with `--dry-run`. With the flag, simulation stays on
until you restart the app. Simulated cleanups are also written to the history.

## Why do some categories need administrator rights?

Windows Temp (`C:\Windows\Temp`) and the Windows Update download cache
(`C:\Windows\SoftwareDistribution\Download`) belong to the system. A standard user cannot delete
most of what is inside them. These categories are marked `advanced`.

The group shows a **Reopen as administrator** button. It restarts Purgo with administrator
rights after the Windows UAC prompt. Your scan results are lost on restart, so scan again. If you
say no to the prompt, nothing changes. Without administrator rights you can still check the
category, but protected files are skipped and listed in the report.

Running as administrator does not loosen any safety rule: the same folders stay protected.
See [ADR 0004](decisions/0004-elevation-by-relaunching.md).

## Why is a category unchecked, or why does it say an app is open?

A category starts unchecked when:

- **The app that owns it is running.** For example, Chrome is open, so its cache is in use. If
  you check it anyway, locked files are skipped without an error. Close the app and scan again
  for the best result.
- **It needs a review first.** Folders such as `.cache`, NuGet and Gradle hold data that is slow
  to download again.
- **It needs administrator rights** and Purgo is not running as administrator.
- **It is `advanced`.** Advanced categories never start checked.
- **It is empty.** There is nothing to clean.

You can check any category yourself. You can also open a category and uncheck single folders
inside it.

Files modified in the last 24 hours are kept in the user temp and Windows Temp categories.

## What are the scan levels and risk badges?

The scan level on the Smart Scan screen chooses what is scanned:

- **Simple** (default): safe categories only, the caches that apps rebuild.
- **Medium:** safe and caution.
- **Complete:** everything, including advanced.

Each category has a badge: safe, caution or advanced. The badge is a hint for you. It does not
change the safety rules. See [ADR 0008](decisions/0008-scan-levels-and-risk.md).

## Why is the shader cache not cleaned by default?

Graphics drivers rebuild the shader cache (DirectX, NVIDIA and AMD) by compiling shaders again
the next time each game runs. That can cause stutter during the first match. So it is a
`caution` category: it appears from the medium level up, starts unchecked and is never part of
the automatic clean. See [ADR 0010](decisions/0010-shader-cache-is-caution.md).

## Does Purgo send any data?

No telemetry, and no other network calls. The only network use is the update check:

- It happens once when the app starts, and when you press "Check now" in Settings.
- It asks GitHub Releases for the latest version and nothing about you or your files.
- Nothing is downloaded until you choose "Install and restart".
- You can turn it off in Settings ("Check for updates").

The app has a restrictive Content Security Policy to enforce this. See
[ADR 0007](decisions/0007-signed-auto-updater.md). If you ever see other network traffic, please
report it (see [SECURITY.md](../SECURITY.md)).

## Why does the installer trigger SmartScreen?

The installers are not code-signed yet. A code-signing certificate costs money, and Windows
SmartScreen warns about any installer that has no known publisher or not enough downloads.
The warning does not mean something was found in the file.

To run it anyway, click **More info**, then **Run anyway**. Only do this for a file you
downloaded from this repository's [Releases](../../../releases) page. You can compare the file
with `Get-FileHash` in PowerShell, or build Purgo yourself (see the [README](../README.md#build-from-source)).

Updates the app installs itself are checked against a signing key.

## How do I undo a cleanup?

- **Large files and duplicates:** open the Recycle Bin and restore them.
- **Startup items:** turn the item back on. Purgo only toggles the entry (the same way Task
  Manager does) and never deletes it.
- **Caches:** they come back when the app needs them. Some apps may take longer to open once.
- **`node_modules`:** run your package manager again.
- **Anything deleted permanently:** it cannot be undone. This is why Purgo asks you to hold the
  button, shows the destination first and offers simulation mode.

## Where does Purgo keep its data?

| What     | Where                                |
| -------- | ------------------------------------ |
| Settings | `%APPDATA%\Purgo\settings.json`      |
| History  | `%LOCALAPPDATA%\Purgo\history.jsonl` |

The history has one line per cleanup, simulated or not: date, categories, bytes and destination.
Individual paths are included only if you turn on the detailed log in Settings.

The time of the last scheduled scan is kept in the app's WebView storage. Purgo does not write a
separate log file. Purgo's own folders are protected: it never cleans them.

Older versions used `LimpaWin` folders. Purgo renames them to `Purgo` on first start.

## Does Purgo run in the background?

Only if you turn on a scheduled scan in Settings. Then closing the window hides Purgo in the
tray instead of quitting, and it scans weekly or monthly and only notifies you. It does not add a
startup entry. The optional automatic clean is off by default and cleans only `autoSafe`
categories, with the same safety rules as a manual clean
([ADR 0006](decisions/0006-scheduled-scan-in-tray.md)).

## Will you add "registry cleaning" or "PC boosting"?

No. Purgo will never optimize the registry, speed up your PC or clean RAM.
