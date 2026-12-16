import { execFileSync } from "node:child_process";
import path from "node:path";
import { download } from "edgedriver";

/** Where Evergreen WebView2 Runtime records its version (per machine, then per user). */
const WEBVIEW2_KEYS = [
  String.raw`HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}`,
  String.raw`HKLM\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}`,
  String.raw`HKCU\Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}`,
];

/** Version of the installed WebView2 Runtime, e.g. `158.0.4370.61`. */
export function webView2Version(): string {
  for (const key of WEBVIEW2_KEYS) {
    try {
      const out = execFileSync("reg", ["query", key, "/v", "pv"], { encoding: "utf8" });
      const match = /pv\s+REG_SZ\s+(\d+(?:\.\d+){3})/.exec(out);
      if (match?.[1] !== undefined) return match[1];
    } catch {
      // Key not present: try the next one.
    }
  }
  throw new Error("WebView2 Runtime is not installed, so there is no driver to match.");
}

/**
 * Path of a `msedgedriver.exe` that matches the installed WebView2 Runtime. tauri-driver needs
 * the same major version as the runtime, or the session does not start. The exact version is
 * tried first, then the latest driver of the same major version.
 */
export async function ensureMsEdgeDriver(cacheRoot: string): Promise<string> {
  const version = webView2Version();
  const major = version.split(".")[0] ?? version;
  const cacheDir = path.join(cacheRoot, version);
  // Printed so a CI failure shows which runtime and driver were paired.
  console.log(`WebView2 Runtime ${version}`);
  try {
    return await download(version, cacheDir);
  } catch (error) {
    console.warn(`No msedgedriver ${version} (${String(error)}); trying the latest ${major}.`);
    return await download(major, path.join(cacheRoot, `${major}-latest`));
  }
}
