# Purgo

An open-source disk cleaner for Windows 10 and 11, built for developers and power users.

> **Em português:** o Purgo é um limpador de disco open-source para Windows 10 e 11. Ele analisa o
> disco sem apagar nada, mostra quanto espaço dá para recuperar (caches de ferramentas de
> desenvolvimento, navegadores, apps Electron, `node_modules` parados, arquivos grandes e
> duplicados) e só limpa o que você marcar. Arquivos seus vão para a Lixeira por padrão, e apagar
> de vez exige segurar o botão. O app tem interface em português e inglês, modo simulação e não
> envia dados para a rede (só a checagem de atualização, que pode ser desligada). Veja as
> [perguntas frequentes](docs/faq.md) (em inglês) e o [guia de contribuição](CONTRIBUTING.md).

Gigabytes disappear on Windows into developer tool caches (npm, pnpm, pip, NuGet…), browser
caches, Electron apps (VS Code, Cursor, Claude, Discord), forgotten `node_modules` folders and
old large files. The built-in tools (Disk Cleanup, Storage Sense) miss most of it. Purgo
finds it.

<!--
  TODO: record the demo GIF (Smart Scan, review, clean in simulation mode) and save it as
  docs/screenshots/demo.gif. Then replace the line below with: ![Purgo demo](docs/screenshots/demo.gif)
-->

_The demo GIF is not recorded yet. It will live in [docs/screenshots](docs/screenshots)._

> [!WARNING]
> Purgo deletes files. Every deletion goes through a single, heavily tested safety module,
> but no software is bug-free. Turn on simulation mode first to see exactly what it would do,
> and keep backups of anything you care about. See [SECURITY.md](SECURITY.md) to report a case
> where it deleted something it should not have.

## Features

- **Smart Scan:** a read-only scan that shows how much space you can recover, by group. You pick
  a scan level before you start: **simple** (safe categories only), **medium** (safe and
  caution) or **complete** (everything). The default is simple.
- **27 cleaning categories** in four groups: System, Development, Apps and AI, and Browsers.
  Each one has a risk badge (safe, caution or advanced). Open a category to see its folders and
  uncheck the ones you want to keep.
- **Large files:** finds big files in your user folder. Nothing is checked by default.
- **node_modules:** finds `node_modules` folders of projects you have not touched for a while.
  Bring them back with your package manager.
- **Duplicates:** finds files with identical content (compared by size, then by BLAKE3 hash) in
  Downloads, Documents, Desktop and folders you add. One copy always stays.
- **Disk map:** a sunburst chart of where the space went, with a ranked list as an accessible
  alternative.
- **Startup items:** lists what starts with Windows and turns items on or off. This is
  reversible and never deletes an entry.
- **Recycle Bin:** shows its size and empties it.
- **Simulation mode, history and settings:** see [Simulation mode](#simulation-mode-and-history).
- **Tray and scheduled scan:** an optional weekly or monthly scan that only notifies you. An
  optional auto clean (off by default) cleans only the categories marked `autoSafe` in the
  catalog, which are caches that apps rebuild on their own.
- **Signed updater:** updates come from GitHub Releases and are checked against a signature. You
  can turn the check off.
- **Portuguese (Brazil) and English**, light, dark or automatic theme, and full keyboard
  support.

## How Purgo keeps your files safe

- **Allowed folders only.** Purgo can only delete inside your user profile, AppData, Temp, and
  two system folders (Windows Temp and the Windows Update download cache).
- **Protected folders are never touched.** This includes Documents, Desktop, Pictures, Videos,
  Music, OneDrive, `.ssh`, `.gnupg`, `.aws`, `.azure`, `.kube`, Windows credential stores,
  browser profiles (only the cache folders are cleaned) and Purgo's own data. The only
  exceptions are files you pick yourself in Large files and Duplicates, and `node_modules`
  folders.
- **No shortcuts.** Symbolic links, junctions, network drives and UNC paths are refused.
- **One door.** Every deletion goes through `src-tauri/src/safety.rs`. The interface never sends
  free paths to delete: the backend builds and checks the plan first. See
  [ADR 0003](docs/decisions/0003-safety-authorization-rules.md).
- **Recycle Bin for your files.** Large files and duplicates go to the Recycle Bin by default.
  Caches are deleted permanently, because moving them to the Recycle Bin frees no space (see the
  [FAQ](docs/faq.md#why-are-caches-deleted-permanently-and-not-sent-to-the-recycle-bin)).
- **Hold to delete.** Permanent deletion needs you to hold the button for 1.5 seconds. A single
  click never deletes anything. Esc cancels.
- **Review first.** Only recommended categories start checked. Advanced categories never do.
  Categories whose app is open start unchecked, and locked files are skipped.
- **Simulation mode.** Runs the whole flow without deleting anything.

## Install

Installers (`.exe` NSIS and `.msi`) are attached to [GitHub Releases](../../releases).

1. Download the installer from the latest release.
2. Optional: check the file. The release page lists the files, and you can compare the size and
   the hash with `Get-FileHash .\Purgo_x.y.z_x64-setup.exe` in PowerShell.
3. Run it.

### SmartScreen warning

The installers are not code-signed yet, so Windows SmartScreen may show "Windows protected your
PC" the first time you run one. The warning is about the missing publisher signature, not about
something found in the file. If you downloaded it from this repository's Releases page:

1. Click **More info**.
2. Click **Run anyway**.

If you do not want to trust a binary, [build it from source](#build-from-source). Updates
installed by the app itself are checked against a signing key, so they do not show this warning
([ADR 0007](docs/decisions/0007-signed-auto-updater.md)).

## Build from source

Requirements:

- Windows 10 22H2+ or Windows 11
- Node.js 22 LTS and pnpm
- Rust stable with the `x86_64-pc-windows-msvc` toolchain
- Visual Studio Build Tools with the "Desktop development with C++" workload
- WebView2 (preinstalled on Windows 11)

```powershell
pnpm install
pnpm tauri dev      # run in development
pnpm tauri build    # build the installers
```

Checks (CI runs the same ones):

```powershell
pnpm lint
pnpm typecheck
pnpm test
cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Simulation mode and history

Turn on **Simulation mode** in Settings, or start the app with `--dry-run` (for a dev build:
`src-tauri\target\debug\purgo.exe --dry-run`). Every cleanup then runs without deleting
anything, and the report says "simulation".

Every cleanup, simulated or not, adds one line to `%LOCALAPPDATA%\Purgo\history.jsonl` with the
date, categories, bytes and destination. Individual paths are written only if you turn on the
detailed log in Settings.

## Administrator rights

Purgo runs as a standard user. Windows Temp and the Windows Update download cache need
administrator rights. Their group shows a "Reopen as administrator" button, which restarts the
app after the UAC prompt ([ADR 0004](docs/decisions/0004-elevation-by-relaunching.md)).
Without it, protected files are skipped and listed in the report.

## Documentation

- [FAQ](docs/faq.md): safety, simulation mode, privacy, SmartScreen, undo, where files live.
- [Adding a category](docs/categories.md): how to add a cleaning category to the catalog.
- [Contributing](CONTRIBUTING.md): setup, commit convention, definition of done.
- [Decisions](docs/decisions): the architecture decision records (ADRs).
- [Security policy](SECURITY.md): how to report a bug that deletes the wrong thing.
- [PLAN.md](PLAN.md): the development plan and its status.

## Roadmap

- [ ] v0.1.0: the first release, with the features above.
- [ ] Later: uninstaller with leftover removal, external drives, `winget upgrade`, a command-line
      interface, macOS and Linux.
- [ ] Planned after v0.1.0: a gaming module (diagnostics and measured, reversible tweaks). It
      does not exist yet. See [ADR 0009](docs/decisions/0009-evidence-based-gaming-module.md).

Purgo will never "optimize the registry", "speed up your PC" or "clean RAM", and it sends no
telemetry.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Adding a new cleaning category usually means editing a
single JSON file: see [docs/categories.md](docs/categories.md).

## License

[MIT](LICENSE)
