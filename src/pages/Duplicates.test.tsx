import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { Shell } from "../app/App";
import { useCleanStore } from "../features/clean/store";
import {
  canCheck,
  defaultDuplicateSelection,
  useDuplicatesStore,
} from "../features/duplicates/store";
import { useNavigation } from "../features/navigation/store";
import { useLanguageStore } from "../i18n";
import { GB, mockBackend, renderWithProviders } from "../test/utils";

const MB = 1024 * 1024;
const R0 = "C:\\Users\\me\\Documents\\report.pdf";
const R1 = "C:\\Users\\me\\Downloads\\report (1).pdf";
const R2 = "C:\\Users\\me\\Desktop\\report.pdf";
const P0 = "C:\\Users\\me\\Documents\\photo.jpg";
const P1 = "C:\\Users\\me\\Downloads\\photo.jpg";

const report = {
  hash: "aa",
  bytes: 200 * MB,
  files: [
    { path: R0, modifiedMs: Date.UTC(2025, 0, 1) },
    { path: R1, modifiedMs: Date.UTC(2026, 0, 1) },
    { path: R2, modifiedMs: Date.UTC(2026, 5, 1) },
  ],
};
const photo = {
  hash: "bb",
  bytes: 5 * MB,
  files: [
    { path: P0, modifiedMs: null },
    { path: P1, modifiedMs: null },
  ],
};

let calls: { cmd: string; args: Record<string, unknown> }[] = [];

beforeEach(() => {
  calls = [];
  useLanguageStore.getState().setPreference("en");
  useDuplicatesStore.setState({
    status: "idle",
    groups: [],
    selected: new Set(),
    progress: null,
    error: null,
  });
  useCleanStore.getState().close();
  useNavigation.setState({ channel: "duplicates" });
  const record =
    (cmd: string, result: unknown) =>
    (args: Record<string, unknown>): unknown => {
      calls.push({ cmd, args });
      return result;
    };
  mockBackend({
    get_disk_usage: record("get_disk_usage", {
      drive: "C:",
      totalBytes: 500 * GB,
      freeBytes: 9 * GB,
    }),
    get_dry_run: record("get_dry_run", { enabled: false, forcedByCli: false }),
    find_duplicates: record("find_duplicates", {
      groups: [report, photo],
      scannedFiles: 900,
      errors: 0,
    }),
    build_clean_plan: record("build_clean_plan", {
      id: "p",
      items: [],
      totalBytes: 0,
      destination: "recycleBin",
      warnings: [],
      dryRun: false,
      expiresInSecs: 600,
    }),
  });
});

describe("duplicates", () => {
  it("groups copies, keeps the oldest unchecked and sums the rest", async () => {
    renderWithProviders(<Shell />);
    await userEvent.click(screen.getByRole("button", { name: "Search" }));

    expect(await screen.findByText(/2 duplicate groups · 405 MB can be freed/)).toBeInTheDocument();
    expect(calls.find((c) => c.cmd === "find_duplicates")?.args).toEqual({ extraFolders: [] });
    expect(screen.getByRole("checkbox", { name: R0 })).not.toBeChecked();
    expect(screen.getByRole("checkbox", { name: R1 })).toBeChecked();
    expect(screen.getByRole("checkbox", { name: R2 })).toBeChecked();
    expect(screen.getAllByText("Oldest (kept)")).toHaveLength(2);
    expect(screen.getByText(/Selected:/).closest("p")).toHaveTextContent(
      "Selected: 405 MB (3 items) · Destination: Recycle Bin",
    );
  });

  it("never lets every copy of a group be checked", async () => {
    renderWithProviders(<Shell />);
    await userEvent.click(screen.getByRole("button", { name: "Search" }));
    const kept = await screen.findByRole("checkbox", { name: P0 });
    expect(kept).toBeDisabled();

    // Unchecking the other copy frees the kept one; checking it then locks the other.
    await userEvent.click(screen.getByRole("checkbox", { name: P1 }));
    expect(kept).toBeEnabled();
    await userEvent.click(kept);
    expect(kept).toBeChecked();
    expect(screen.getByRole("checkbox", { name: P1 })).toBeDisabled();
  });

  it("sends the checked copies to the Recycle Bin", async () => {
    renderWithProviders(<Shell />);
    await userEvent.click(screen.getByRole("button", { name: "Search" }));
    const list = await screen.findByRole("list", { name: "Duplicates" });
    await userEvent.click(within(list).getByRole("checkbox", { name: R2 }));
    await userEvent.click(screen.getByRole("button", { name: "Clean" }));
    await screen.findByRole("dialog");
    expect(calls.find((c) => c.cmd === "build_clean_plan")?.args).toEqual({
      selection: {
        items: [
          { path: R1, kind: "duplicate" },
          { path: P1, kind: "duplicate" },
        ],
      },
    });
  });
});

describe("selection rules", () => {
  it("checks every copy but the oldest, and only while another stays", () => {
    const selected = defaultDuplicateSelection([report]);
    expect([...selected]).toEqual([R1, R2]);
    expect(canCheck(report, R0, selected)).toBe(false);
    selected.delete(R2);
    expect(canCheck(report, R0, selected)).toBe(true);
  });
});
