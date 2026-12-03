import { act, fireEvent, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { Shell } from "../app/App";
import { useCleanStore } from "../features/clean/store";
import { DEFAULT_MIN_MB, useLargeFilesStore } from "../features/largeFiles/store";
import { useNavigation } from "../features/navigation/store";
import { useLanguageStore } from "../i18n";
import { GB, commandError, mockBackend, renderWithProviders } from "../test/utils";
import { splitPath } from "./LargeFiles";

const files = [
  {
    path: "C:\\Users\\me\\Downloads\\setup.iso",
    bytes: 2 * GB,
    modifiedMs: Date.UTC(2026, 0, 5),
    accessedMs: Date.UTC(2026, 0, 6),
  },
  {
    path: "C:\\Users\\me\\Videos\\movie.mkv",
    bytes: 4 * GB,
    modifiedMs: null,
    accessedMs: null,
  },
];

let calls: { cmd: string; args: Record<string, unknown> }[] = [];

function backend(overrides: Record<string, (args: Record<string, unknown>) => unknown> = {}) {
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
    find_large_files: record("find_large_files", {
      files,
      matched: 2,
      scannedFiles: 12000,
      errors: 0,
    }),
    build_clean_plan: record("build_clean_plan", {
      id: "p",
      items: [
        {
          categoryId: null,
          nameKey: null,
          path: files[1]?.path,
          mode: "files",
          risk: null,
          bytes: 4 * GB,
          files: 1,
          destination: "recycleBin",
          denied: 0,
        },
      ],
      totalBytes: 4 * GB,
      destination: "recycleBin",
      warnings: [],
      dryRun: false,
      expiresInSecs: 600,
    }),
    ...overrides,
  });
}

beforeEach(() => {
  calls = [];
  useLanguageStore.getState().setPreference("en");
  useLargeFilesStore.setState({
    status: "idle",
    minMb: DEFAULT_MIN_MB,
    files: [],
    matched: 0,
    selected: new Set(),
    progress: null,
    error: null,
  });
  useCleanStore.getState().close();
  useNavigation.setState({ channel: "largeFiles" });
  backend();
});

describe("large files", () => {
  it("searches with the chosen minimum and lists files largest first, none checked", async () => {
    renderWithProviders(<Shell />);
    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Minimum size" }), "1024");
    await userEvent.click(screen.getByRole("button", { name: "Search" }));

    const list = await screen.findByRole("list", { name: "Large files" });
    expect(calls.find((c) => c.cmd === "find_large_files")?.args).toEqual({ minMb: 1024 });
    const boxes = within(list).getAllByRole("checkbox");
    expect(boxes.map((b) => b.getAttribute("aria-label"))).toEqual(["movie.mkv", "setup.iso"]);
    expect(boxes.every((b) => !(b as HTMLInputElement).checked)).toBe(true);
    expect(within(list).getByText("C:\\Users\\me\\Videos")).toBeInTheDocument();
    expect(within(list).getByText("Unknown")).toBeInTheDocument();
    expect(screen.getByText("Last access")).toBeInTheDocument();
    expect(screen.getByText(/Selected:/).closest("p")).toHaveTextContent(
      "Selected: 0 B (0 items) · Destination: Recycle Bin",
    );
  });

  it("sends the checked files to the Recycle Bin by path", async () => {
    renderWithProviders(<Shell />);
    await userEvent.click(screen.getByRole("button", { name: "Search" }));
    await userEvent.click(await screen.findByRole("checkbox", { name: "movie.mkv" }));
    await userEvent.click(screen.getByRole("button", { name: "Clean" }));

    const dialog = await screen.findByRole("dialog", { name: "Confirm cleanup" });
    expect(calls.find((c) => c.cmd === "build_clean_plan")?.args).toEqual({
      selection: { items: [{ path: files[1]?.path, kind: "largeFile" }] },
    });
    expect(within(dialog).getByText(/moved to the Recycle Bin/)).toBeInTheDocument();
    expect(within(dialog).getByRole("button", { name: "Move to Recycle Bin" })).toBeInTheDocument();
  });

  it("shows progress and can be cancelled", async () => {
    let fail: (e: unknown) => void = () => undefined;
    backend({
      find_large_files: () =>
        new Promise((_, reject) => {
          fail = reject;
        }),
      cancel_scan: () => {
        fail({ kind: "cancelled", message: "" });
        return true;
      },
    });
    renderWithProviders(<Shell />);
    await userEvent.click(screen.getByRole("button", { name: "Search" }));
    expect(await screen.findByText(/0 files read/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(await screen.findByText("Find the files that take the most space")).toBeInTheDocument();
  });

  it("shows errors with a retry", async () => {
    backend({ find_large_files: () => commandError("environment") });
    renderWithProviders(<Shell />);
    fireEvent.click(screen.getByRole("button", { name: "Search" }));
    await act(async () => {
      await Promise.resolve();
    });
    expect(await screen.findByRole("button", { name: "Try again" })).toBeInTheDocument();
  });
});

describe("splitPath", () => {
  it("separates the file name from its folder", () => {
    expect(splitPath("C:\\a\\b\\file.iso")).toEqual({ name: "file.iso", folder: "C:\\a\\b" });
    expect(splitPath("file.iso")).toEqual({ name: "file.iso", folder: "" });
  });
});
