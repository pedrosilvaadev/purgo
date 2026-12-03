import { act, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { Shell } from "../../app/App";
import { useLanguageStore } from "../../i18n";
import { GB, mockBackend, renderWithProviders } from "../../test/utils";
import { useCleanStore } from "../clean/store";
import { useUpdateStore } from "./store";

const updater = vi.hoisted(() => ({
  result: null as { version: string; downloadAndInstall: () => Promise<void> } | null,
  installed: 0,
  relaunched: 0,
  fail: false,
}));

vi.mock("@tauri-apps/plugin-updater", () => ({
  check: () =>
    updater.fail ? Promise.reject(new Error("offline")) : Promise.resolve(updater.result),
}));
vi.mock("@tauri-apps/plugin-process", () => ({
  relaunch: () => {
    updater.relaunched += 1;
    return Promise.resolve();
  },
}));

beforeEach(() => {
  updater.result = {
    version: "0.2.0",
    downloadAndInstall: () => {
      updater.installed += 1;
      return Promise.resolve();
    },
  };
  updater.installed = 0;
  updater.relaunched = 0;
  updater.fail = false;
  useUpdateStore.setState({ status: "idle", version: null, dismissed: false, update: null });
  useCleanStore.getState().close();
  useLanguageStore.getState().setPreference("en");
  mockBackend({
    get_disk_usage: () => ({ drive: "C:", totalBytes: 500 * GB, freeBytes: 9 * GB }),
    get_dry_run: () => ({ enabled: false, forcedByCli: false }),
  });
});

describe("updates", () => {
  it("offers a newer version and installs it, then restarts", async () => {
    renderWithProviders(<Shell />);
    await act(() => useUpdateStore.getState().check());
    expect(screen.getByText("LimpaWin 0.2.0 is available.")).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "Install and restart" }));
    expect(updater.installed).toBe(1);
    expect(updater.relaunched).toBe(1);
  });

  it("can be put off until the next check", async () => {
    renderWithProviders(<Shell />);
    await act(() => useUpdateStore.getState().check());
    await userEvent.click(screen.getByRole("button", { name: "Later" }));
    expect(screen.queryByText("LimpaWin 0.2.0 is available.")).not.toBeInTheDocument();
  });

  it("does not install while a cleanup runs", async () => {
    await useUpdateStore.getState().check();
    useCleanStore.setState({ phase: "cleaning" });
    await useUpdateStore.getState().install();
    expect(updater.installed).toBe(0);
    expect(useUpdateStore.getState().status).toBe("available");
  });

  it("reports no update and failures", async () => {
    updater.result = null;
    await useUpdateStore.getState().check();
    expect(useUpdateStore.getState().status).toBe("none");
    updater.fail = true;
    await useUpdateStore.getState().check();
    expect(useUpdateStore.getState().status).toBe("error");
  });
});
