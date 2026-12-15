import { spawn, spawnSync, type ChildProcess } from "node:child_process";
import fs from "node:fs";
import net from "node:net";
import os from "node:os";
import path from "node:path";
import { PROFILE_ENV, createFakeProfile, removeFakeProfile } from "./support/fake-profile";
import { ensureMsEdgeDriver } from "./support/msedgedriver";

const REPO_ROOT = path.resolve(import.meta.dirname, "..");
const APP = path.join(REPO_ROOT, "src-tauri", "target", "debug", "purgo.exe");
const DRIVER_CACHE = path.join(REPO_ROOT, "node_modules", ".cache", "purgo-e2e", "msedgedriver");
const TAURI_DRIVER_PORT = 4444;
let tauriDriver: ChildProcess | undefined;

function tauriDriverBinary(): string {
  const cargoBin = path.join(os.homedir(), ".cargo", "bin", "tauri-driver.exe");
  return fs.existsSync(cargoBin) ? cargoBin : "tauri-driver";
}

function waitForPort(port: number, timeoutMs: number): Promise<void> {
  const deadline = Date.now() + timeoutMs;
  return new Promise((resolve, reject) => {
    const attempt = () => {
      const socket = net.connect({ port, host: "127.0.0.1" });
      socket.once("connect", () => {
        socket.destroy();
        resolve();
      });
      socket.once("error", () => {
        socket.destroy();
        if (Date.now() > deadline) reject(new Error(`tauri-driver did not open port ${port}`));
        else setTimeout(attempt, 250);
      });
    };
    attempt();
  });
}

/** Stops tauri-driver and the processes it started (msedgedriver, the app), by PID. */
function stopTauriDriver(): void {
  const pid = tauriDriver?.pid;
  tauriDriver = undefined;
  if (pid === undefined) return;
  spawnSync("taskkill", ["/PID", String(pid), "/T", "/F"], { stdio: "ignore" });
}

export const config: WebdriverIO.Config = {
  runner: "local",
  hostname: "127.0.0.1",
  port: TAURI_DRIVER_PORT,
  path: "/",
  specs: ["./specs/**/*.e2e.ts"],
  maxInstances: 1,
  capabilities: [
    {
      // Classic WebDriver only: tauri-driver does not speak BiDi.
      "wdio:enforceWebDriverClassic": true,
      "tauri:options": {
        application: APP,
        // Every cleanup is a simulation, whatever the test does.
        args: ["--dry-run"],
      },
    } as WebdriverIO.Capabilities,
  ],
  logLevel: "warn",
  waitforTimeout: 15_000,
  connectionRetryTimeout: 120_000,
  connectionRetryCount: 0,
  framework: "mocha",
  reporters: ["spec"],
  mochaOpts: { ui: "bdd", timeout: 120_000 },

  async onPrepare() {
    if (!fs.existsSync(APP)) {
      throw new Error(`${APP} not found. Build it first: pnpm e2e:build`);
    }
    const nativeDriver = await ensureMsEdgeDriver(DRIVER_CACHE);
    const profile = createFakeProfile();
    process.env[PROFILE_ENV] = profile.root;
    fs.writeFileSync(path.join(profile.root, "profile.json"), JSON.stringify(profile));
    try {
      // The app and WebView2 inherit this environment through tauri-driver and msedgedriver.
      tauriDriver = spawn(tauriDriverBinary(), ["--native-driver", nativeDriver], {
        env: { ...process.env, ...profile.env },
        stdio: ["ignore", "inherit", "inherit"],
      });
      tauriDriver.once("error", (error) => {
        console.error(
          `could not start tauri-driver (cargo install tauri-driver --locked): ${error.message}`,
        );
      });
      await waitForPort(TAURI_DRIVER_PORT, 30_000);
    } catch (error) {
      stopTauriDriver();
      removeFakeProfile(profile.root);
      throw error;
    }
  },

  onComplete() {
    stopTauriDriver();
    const root = process.env[PROFILE_ENV];
    if (root !== undefined) removeFakeProfile(root);
  },
};
