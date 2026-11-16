# PowerShell prototype

This folder is meant to hold the original PowerShell prototype (`LimpaWin.ps1` and its launcher
`LimpaWin.bat`). It implements most of the category catalog and serves as a **behavior
reference** for the Rust backend.

The prototype files were not available when the repository was created, so they have not been
added yet. See [ADR 0001](../docs/decisions/0001-bootstrap-toolchain-and-scope.md).

The prototype is not part of the app, is not built or tested by CI, and should not be run as a
replacement for LimpaWin: it does not use the safety module.
