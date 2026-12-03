# 0007. Signed auto-updater from GitHub Releases

- Status: accepted
- Date: 2026-12-02

## Context

PLAN.md step 6.4 asks for automatic updates with signatures, and a setting to turn the check off.
An updater that installs whatever a server sends is a way to run code on every user's machine, so
the trust chain has to be explicit.

## Decision

- Use `tauri-plugin-updater`. Every release file is signed with a minisign key. The app holds
  only the **public** key (in `tauri.conf.json`) and refuses any download whose signature does
  not match it.
- The **private** key never enters the repository. It lives in the maintainer's profile
  (`%USERPROFILE%\.tauri\limpawin.key`, protected by a password) and in two GitHub Actions secrets,
  `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, which the release workflow
  passes to `tauri-action`.
- The endpoint is `latest.json` of the latest GitHub Release of this public repository; the
  release workflow uploads it with the signed installers. Downloads go over HTTPS.
- The app checks once per launch when "Check for updates" is on (the default), and the settings
  screen has "Check now". Nothing is downloaded until the user chooses "Install and restart",
  which is refused while a cleanup runs. The Windows installer runs in passive mode (progress
  only, no questions), then the app restarts.

## Consequences

- Losing the private key means installed copies can no longer be updated automatically; keep a
  backup of the key file and its password outside the machine.
- A leaked private key lets an attacker sign updates: rotate it (new key pair, new public key in
  a release users install by hand) and remove the old secrets.
