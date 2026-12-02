# LimpaWin

An open-source disk cleaner for Windows 10 and 11, built for developers and power users.

Gigabytes disappear on Windows into developer tool caches (npm, pnpm, pip, NuGet…), browser
caches, Electron apps (VS Code, Cursor, Claude, Discord), forgotten `node_modules` folders and
old large files. The built-in tools (Disk Cleanup, Storage Sense) miss most of it. LimpaWin
finds it:

- **Smart Scan:** a read-only scan that shows how much space you can recover, by category.
- **Review first:** you choose what goes. The only items checked by default are caches that apps
  rebuild on their own.
- **Strong safeguards:** an allowlist of folders, protected folders that are never touched, the
  Recycle Bin by default for your own files, and a press-and-hold confirmation for permanent
  deletion.

> [!WARNING]
> LimpaWin deletes files. Every deletion goes through a single, heavily tested safety module,
> but no software is bug-free. Run it with `--dry-run` first to see exactly what it would do,
> and keep backups of anything you care about. See [SECURITY.md](SECURITY.md) to report a case
> where it deleted something it should not have.

## Status

Early development, not usable yet. See the [roadmap](#roadmap) and [PLAN.md](PLAN.md).

## Install

Starting with v0.1.0, installers (`.exe` NSIS and `.msi`) will be attached to
[GitHub Releases](../../releases).

The installers are not code-signed yet, so Windows SmartScreen may warn you the first time you
run them. Choose **More info → Run anyway** if you trust the download.

## Build from source

Requirements:

- Windows 10 22H2+ or Windows 11
- Node.js 22 LTS and pnpm 9+
- Rust stable with the `x86_64-pc-windows-msvc` toolchain
- Visual Studio Build Tools with the "Desktop development with C++" workload
- WebView2 (preinstalled on Windows 11)

```powershell
pnpm install
pnpm tauri dev      # run in development
pnpm tauri build    # build the installers
```

### Simulation mode and history

Start the app with `--dry-run` (for a dev build: `src-tauri\target\debug\limpawin.exe --dry-run`)
to simulate every cleanup: nothing is deleted and the report says "simulation". The same mode
can be turned on in Settings. Every cleanup, simulated or not, adds one line to
`%LOCALAPPDATA%\LimpaWin\history.jsonl` with the date, categories, bytes and destination.

### Administrator rights

LimpaWin runs as a standard user. Windows Temp and the Windows Update download cache need
administrator rights. Their group shows a "Reopen as administrator" button, which restarts the
app after the UAC prompt ([ADR 0004](docs/decisions/0004-elevation-by-relaunching.md)).
Without it, protected files are skipped and listed in the report.

## Screenshots

Coming soon. They will live in [docs/screenshots](docs/screenshots).

## Roadmap

- [ ] v0.1.0: Smart Scan, 27 cleaning categories, large files, stale `node_modules`,
      duplicates, disk map, startup items, dry-run mode, history, pt-BR and English.
- [ ] Later: uninstaller with leftover removal, external drives, `winget upgrade`, a CLI,
      macOS and Linux.

LimpaWin will never "optimize the registry", "speed up your PC", "clean RAM" or send
telemetry.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Adding a new cleaning category usually means editing a
single JSON file.

## License

[MIT](LICENSE)
