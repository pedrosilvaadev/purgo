import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { Shell } from "../app/App";
import { useDuplicatesStore } from "../features/duplicates/store";
import { useLargeFilesStore } from "../features/largeFiles/store";
import { useNavigation } from "../features/navigation/store";
import type { Settings } from "../features/settings/hooks";
import { useThemeStore } from "../features/theme/store";
import { useLanguageStore } from "../i18n";
import { GB, mockBackend, renderWithProviders } from "../test/utils";

const picked = vi.hoisted(() => ({ folder: "D:\\Fotos" }));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: () => Promise.resolve(picked.folder),
}));

const DEFAULTS: Settings = {
  language: "en",
  theme: "auto",
  largeFilesMinMb: 300,
  nodeModulesDays: 90,
  duplicateFolders: [],
  dryRun: false,
  verboseLog: false,
  checkUpdates: true,
};

let saved: Settings[] = [];
let stored: Settings = DEFAULTS;

beforeEach(() => {
  saved = [];
  stored = { ...DEFAULTS, largeFilesMinMb: 1024, duplicateFolders: ["E:\\Backup"] };
  useLanguageStore.getState().setPreference("en");
  useThemeStore.getState().setMode("auto");
  useNavigation.setState({ channel: "settings" });
  mockBackend({
    get_disk_usage: () => ({ drive: "C:", totalBytes: 500 * GB, freeBytes: 9 * GB }),
    get_dry_run: () => ({ enabled: stored.dryRun, forcedByCli: false }),
    get_settings: () => stored,
    update_settings: (args) => {
      stored = args.settings as Settings;
      saved.push(stored);
      return stored;
    },
    reset_settings: () => {
      stored = { ...DEFAULTS, language: "auto" };
      return stored;
    },
  });
});

describe("settings", () => {
  it("loads saved settings into the screen and the scan defaults", async () => {
    renderWithProviders(<Shell />);
    const size = await screen.findByLabelText("Minimum size of a large file");
    expect(size).toHaveValue("1024");
    expect(useLargeFilesStore.getState().minMb).toBe(1024);
    expect(useDuplicatesStore.getState().extraFolders).toEqual(["E:\\Backup"]);
    expect(screen.getByRole("checkbox", { name: "Check for updates" })).toBeChecked();
  });

  it("saves each change with the other settings kept", async () => {
    renderWithProviders(<Shell />);
    await userEvent.selectOptions(
      await screen.findByLabelText("node_modules unused for more than"),
      "30",
    );
    expect(saved.at(-1)).toEqual({
      ...DEFAULTS,
      largeFilesMinMb: 1024,
      duplicateFolders: ["E:\\Backup"],
      nodeModulesDays: 30,
    });

    await userEvent.click(screen.getByRole("radio", { name: "Dark" }));
    expect(saved.at(-1)?.theme).toBe("dark");
    expect(useThemeStore.getState().mode).toBe("dark");

    await userEvent.click(screen.getByRole("checkbox", { name: "Detailed log" }));
    expect(saved.at(-1)?.verboseLog).toBe(true);
  });

  it("adds and removes extra duplicate folders", async () => {
    renderWithProviders(<Shell />);
    await userEvent.click(await screen.findByRole("button", { name: "Add folder…" }));
    expect(saved.at(-1)?.duplicateFolders).toEqual(["E:\\Backup", "D:\\Fotos"]);

    const list = await screen.findByRole("list", { name: "Extra folders for duplicates" });
    await userEvent.click(within(list).getByRole("button", { name: "Remove E:\\Backup" }));
    expect(saved.at(-1)?.duplicateFolders).toEqual(["D:\\Fotos"]);
  });

  it("restores defaults only after confirming", async () => {
    renderWithProviders(<Shell />);
    await userEvent.click(await screen.findByRole("button", { name: "Restore defaults" }));
    await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(stored.largeFilesMinMb).toBe(1024);

    await userEvent.click(screen.getByRole("button", { name: "Restore defaults" }));
    await userEvent.click(screen.getByRole("button", { name: "Restore" }));
    expect(await screen.findByLabelText("Minimum size of a large file")).toHaveValue("300");
    expect(useDuplicatesStore.getState().extraFolders).toEqual([]);
  });
});
