import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const MIB = 1024 * 1024;
const DAY_MS = 24 * 60 * 60 * 1000;

/** A file the test creates, with the size the app is expected to report for it. */
export interface FakeFile {
  /** Category id from `catalog.json` the file belongs to. */
  category: string;
  path: string;
  bytes: number;
}

export interface FakeProfile {
  root: string;
  /** Variables that point the app (and WebView2) at the fake profile. */
  env: Record<string, string>;
  files: FakeFile[];
  /** `%LOCALAPPDATA%\Purgo\history.jsonl` of the fake profile. */
  historyFile: string;
}

/** Env var that tells the specs where the fake profile is (the wdio workers inherit it). */
export const PROFILE_ENV = "PURGO_E2E_PROFILE";

/** Prefix of every directory this module creates, also used to guard the cleanup. */
const ROOT_PREFIX = "purgo-e2e-";

/**
 * Builds a Windows profile in a new temporary directory, with known cache files in categories of
 * the simple scan level, and the settings the test needs. Nothing outside `root` is touched.
 */
export function createFakeProfile(): FakeProfile {
  const root = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), ROOT_PREFIX)));
  const userProfile = path.join(root, "Users", "me");
  const localAppData = path.join(userProfile, "AppData", "Local");
  const appData = path.join(userProfile, "AppData", "Roaming");
  const temp = path.join(localAppData, "Temp");
  // Outside LOCALAPPDATA so the scan never sees WebView2's own cache.
  const webviewData = path.join(root, "webview2");
  for (const dir of [userProfile, localAppData, appData, temp, webviewData]) {
    fs.mkdirSync(dir, { recursive: true });
  }

  // English, no update check (the updater would reach for the network).
  const settingsDir = path.join(appData, "Purgo");
  fs.mkdirSync(settingsDir, { recursive: true });
  fs.writeFileSync(
    path.join(settingsDir, "settings.json"),
    JSON.stringify({ language: "en", checkUpdates: false }),
  );

  // Sizes are distinct multiples of 1 MiB, so the totals read "1 MB", "2 MB", "3 MB", ...
  const files: FakeFile[] = [
    // user-temp keeps files changed in the last 24 hours, so the date goes back three days.
    { category: "user-temp", path: path.join(temp, "old-session", "cache.bin"), bytes: MIB },
    {
      category: "npm",
      path: path.join(localAppData, "npm-cache", "_cacache", "content-v2", "aa", "blob"),
      bytes: 2 * MIB,
    },
    {
      category: "python",
      path: path.join(localAppData, "pip", "cache", "http", "wheel.bin"),
      bytes: 1.5 * MIB,
    },
    {
      category: "python",
      path: path.join(localAppData, "uv", "cache", "archive.bin"),
      bytes: 1.5 * MIB,
    },
  ];
  const old = new Date(Date.now() - 3 * DAY_MS);
  for (const file of files) {
    fs.mkdirSync(path.dirname(file.path), { recursive: true });
    fs.writeFileSync(file.path, Buffer.alloc(file.bytes, 0x61));
    fs.utimesSync(file.path, old, old);
  }

  return {
    root,
    files,
    historyFile: path.join(localAppData, "Purgo", "history.jsonl"),
    env: {
      USERPROFILE: userProfile,
      LOCALAPPDATA: localAppData,
      APPDATA: appData,
      TEMP: temp,
      TMP: temp,
      // WINDIR is left alone. WebView2 did not start on the CI runner while it was redirected (a
      // suspected cause, not a proven one), and the only categories under it (windows-temp,
      // windows-update) are advanced, so the simple scan never reads them.
      WEBVIEW2_USER_DATA_FOLDER: webviewData,
    },
  };
}

/** The profile `onPrepare` created, read back inside a spec. */
export function loadFakeProfile(): FakeProfile {
  const root = process.env[PROFILE_ENV];
  if (root === undefined) throw new Error(`${PROFILE_ENV} is not set: run the specs with pnpm e2e`);
  return JSON.parse(fs.readFileSync(path.join(root, "profile.json"), "utf8")) as FakeProfile;
}

/** Total size of the files of the given categories. */
export function bytesOf(profile: FakeProfile, ...categories: string[]): number {
  return profile.files
    .filter((f) => categories.includes(f.category))
    .reduce((sum, f) => sum + f.bytes, 0);
}

/** Removes the fake profile. Refuses any directory that this module did not create. */
export function removeFakeProfile(root: string): void {
  const inTmp = path.dirname(root) === fs.realpathSync(os.tmpdir());
  if (!inTmp || !path.basename(root).startsWith(ROOT_PREFIX)) {
    throw new Error(`refusing to remove ${root}: not a fake profile`);
  }
  fs.rmSync(root, { recursive: true, force: true, maxRetries: 10, retryDelay: 500 });
}
