# Adding a cleaning category

Purgo cleans what is listed in the catalog:
[`src-tauri/src/categories/catalog.json`](../src-tauri/src/categories/catalog.json). Most new
categories need only a JSON entry and two translations. No Rust code changes.

Before you start, read the rules in this page about what is allowed. A category that targets
anything but a cache or temporary data will not be accepted.

## The short version

1. Open an issue with the [new category template](../.github/ISSUE_TEMPLATE/category.yml) (or
   go straight to a pull request if you have the sources).
2. Add one entry to `catalog.json`.
3. Add the name (and the note, if any) to `src/i18n/en.json` and `src/i18n/pt-BR.json`.
4. Update the tests and the snapshot (see [Tests](#tests)).
5. Open a pull request. The title must follow [Conventional Commits](../CONTRIBUTING.md#commit-messages),
   for example `feat(categories): add jetbrains rider cache`.

## An example

This is a made-up entry. The path is only an illustration: do not copy it into the catalog.

```json
{
  "id": "example-app",
  "group": "apps",
  "nameKey": "category.exampleApp.name",
  "noteKey": "category.exampleApp.note",
  "paths": ["%LOCALAPPDATA%\\ExampleApp\\{Cache,GPUCache}", "%APPDATA%\\ExampleApp\\logs"],
  "mode": "contents",
  "defaultChecked": true,
  "requiresAdmin": false,
  "processNames": ["ExampleApp"],
  "minAgeHours": 24,
  "exclude": ["*.keep"],
  "autoSafe": true,
  "risk": "safe"
}
```

And the matching translations, inside the `category` object of `src/i18n/en.json`:

```json
"exampleApp": {
  "name": "Example App",
  "note": "Logs and caches. The app rebuilds them on the next start."
}
```

Add the same keys in `src/i18n/pt-BR.json`, with the Portuguese text. Both files must have the
keys.

## Fields

Unknown fields are rejected. Fields marked "required" must be present.

| Field            | Required            | Values and rules                                                                                                                                                                   |
| ---------------- | ------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `id`             | yes                 | Unique. Kebab-case: only `a-z`, `0-9` and `-`.                                                                                                                                     |
| `group`          | yes                 | `system`, `dev`, `apps` or `browsers`. The group decides which sidebar channel lists it.                                                                                           |
| `nameKey`        | yes                 | i18n key. Must start with `category.`. By convention `category.<camelCaseId>.name`.                                                                                                |
| `noteKey`        | no                  | i18n key for a short note under the name. Must start with `category.`. The shared `category.reviewFirst.note` exists for "review before cleaning".                                 |
| `paths`          | by `mode`           | List of path patterns. See [Paths](#paths).                                                                                                                                        |
| `mode`           | yes                 | `contents`, `files`, `recycleBin` or `command`. See [Modes](#modes).                                                                                                               |
| `defaultChecked` | yes                 | `true` if the category starts checked. Use `false` for anything the user should review first.                                                                                      |
| `requiresAdmin`  | yes                 | `true` if the files need administrator rights. Forces `risk: advanced`.                                                                                                            |
| `processNames`   | no                  | Process names of the app that owns the data. Case-insensitive, and `.exe` is optional (`Code` matches `Code.exe`). While one runs, the category starts unchecked and shows a note. |
| `minAgeHours`    | no                  | Whole number greater than 0. Files modified more recently than this are kept.                                                                                                      |
| `exclude`        | no                  | File or folder names (with `*` wildcards) that are kept inside the category.                                                                                                       |
| `autoSafe`       | yes                 | `true` only if the app rebuilds the data on its own. Allows the scheduled auto clean to include it. Forces `risk: safe`, and cannot be combined with `requiresAdmin`.              |
| `risk`           | yes                 | `safe`, `caution` or `advanced`. See [Risk](#risk).                                                                                                                                |
| `stopServices`   | no                  | Windows services stopped during the clean (used by `windows-update` for `wuauserv`).                                                                                               |
| `command`        | with `mode command` | The program and its arguments, as a list. Only valid with `mode: command`.                                                                                                         |
| `infoCommand`    | no                  | A command that only reports a size or status (for example `docker system df`). Only valid with `mode: command`.                                                                    |

## Paths

Every path starts with one of these variables:

| Variable         | Folder                           |
| ---------------- | -------------------------------- |
| `%USERPROFILE%`  | `C:\Users\<you>`                 |
| `%LOCALAPPDATA%` | `C:\Users\<you>\AppData\Local`   |
| `%APPDATA%`      | `C:\Users\<you>\AppData\Roaming` |
| `%TEMP%`         | the user's temp folder           |
| `%WINDIR%`       | `C:\Windows`                     |

Rules:

- Use `\\` between folders in JSON (`"%LOCALAPPDATA%\\npm-cache"`).
- A `*` matches any text inside one folder or file name, never across `\`. Matching ignores case.
  Example: `Profile *` matches `Profile 1` and `Profile 12`.
- `{a,b}` lists alternatives. `x\{a,b}\{c,d}` expands to four paths. Braces cannot be nested.
- No `.` or `..` segments, no empty segments (`\\\\` in JSON), no wildcard in the variable.
- Only paths that exist on the machine are used. A path that is missing is simply skipped.
- Purgo does not step through a junction or symbolic link while it resolves a pattern.

Do not use your own user name or a drive letter. Use the variables.

## Modes

| `mode`       | What it does                                                                             | Paths                 |
| ------------ | ---------------------------------------------------------------------------------------- | --------------------- |
| `contents`   | Deletes what is inside each folder. The folder itself stays.                             | At least one folder.  |
| `files`      | Deletes the files that match the patterns. The last segment must be a file name pattern. | At least one pattern. |
| `recycleBin` | Empties the Recycle Bin with the Windows API. Used only by `recycle-bin`.                | None.                 |
| `command`    | Runs an external command after confirmation. Used only by `docker`. Needs `command`.     | None.                 |

New categories almost always use `contents` or `files`. A `command` category needs a strong
reason and a review of the exact command.

## Risk

`risk` is a label for the interface (ADR
[0008](decisions/0008-scan-levels-and-risk.md)). It decides which scan level includes the
category and which badge it gets. It does not relax any safety rule.

| `risk`     | Meaning                                                                         | Scan levels              |
| ---------- | ------------------------------------------------------------------------------- | ------------------------ |
| `safe`     | A cache the owning app rebuilds without the user noticing.                      | simple, medium, complete |
| `caution`  | Harmless to delete, but the user may lose something or the app slows down once. | medium, complete         |
| `advanced` | Needs administrator rights or runs a command.                                   | complete                 |

The validator enforces these links and rejects the entry otherwise:

- `requiresAdmin: true` or `mode: command` means `risk: advanced`.
- `autoSafe: true` means `risk: safe`, and `requiresAdmin` must be `false`.

When in doubt, pick the more careful value. For example, the shader cache is `caution` because
games stutter while it is rebuilt ([ADR 0010](decisions/0010-shader-cache-is-caution.md)).
Chat apps are `caution` too. Advanced categories never start checked.

## What the safety rules refuse, whatever the catalog says

The catalog says what you _propose_. The safety module decides what is _allowed_
([ADR 0003](decisions/0003-safety-authorization-rules.md)). Even with a valid entry, Purgo
refuses:

- Anything outside the allowed roots: your profile, `%LOCALAPPDATA%`, `%APPDATA%`, `%TEMP%`,
  `C:\Windows\Temp` and `C:\Windows\SoftwareDistribution\Download`.
- The allowed root itself. Only its contents can go.
- Protected folders: Documents, Desktop, Pictures, Videos, Music, OneDrive, `.ssh`, `.gnupg`,
  `.aws`, `.azure`, `.kube`, the Windows Credentials and Protect folders, and Purgo's own data.
- Browser profile data outside the cache folders you list (cookies, passwords, history).
- Any path that goes through a symbolic link, junction, network drive or UNC path.
- Any path that is not strictly inside one of the category's own resolved folders.

So list the cache folder itself, never its parent. For a browser, list `Cache`, `Code Cache`,
`GPUCache` and similar, not the profile.

## Tests

Run these from `src-tauri`:

```powershell
cargo test --test categories
cargo test
```

A new category usually needs these changes in `src-tauri/tests/categories.rs`:

- `embedded_catalog_is_valid_and_complete` checks the total (27) and the number per group.
  Update the numbers.
- `path_expansion_snapshot` stores every expanded path in
  `src-tauri/tests/snapshots/categories__path_expansion_snapshot.snap`. A new category changes
  it, so the test fails until you accept the new snapshot.

To review and accept the snapshot, use [cargo-insta](https://insta.rs/docs/cli/):

```powershell
cargo install cargo-insta          # once
cargo insta test --test categories # runs the test and collects the changes
cargo insta review                 # shows the diff; accept only the lines of your category
```

Check that the diff has only your category. Then commit the updated `.snap` file.

Also run the front-end tests (`pnpm test`) and `pnpm lint`. The lint checks that no text is
hard-coded.

## Checklist for the pull request

- [ ] The paths target only a cache or temporary data.
- [ ] The paths use variables, with no user name and no drive letter.
- [ ] `autoSafe` is `true` only if the app rebuilds the data by itself.
- [ ] `processNames` lists the app that locks the files.
- [ ] `risk` follows the table above.
- [ ] Names and notes exist in `en.json` and `pt-BR.json`.
- [ ] The count in `embedded_catalog_is_valid_and_complete` and the snapshot are updated.
- [ ] You linked a source (the app's documentation or a discussion) saying the folder is safe to
      delete.
