import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { useCleanStore } from "../features/clean/store";
import { useDuplicatesStore } from "../features/duplicates/store";
import { useLargeFilesStore } from "../features/largeFiles/store";
import type { ChannelId } from "../features/navigation/channels";
import { useNavigation } from "../features/navigation/store";
import { useNodeModulesStore } from "../features/nodeModules/store";
import { defaultSelection, useScanStore } from "../features/scan/store";
import { useSpaceLensStore, type TreeNode } from "../features/spaceLens/store";
import { useLanguageStore } from "../i18n";
import { sampleResults } from "../test/fixtures";
import { expectNoA11yViolations } from "../test/axe";
import { GB, commandError, mockBackend, renderWithProviders } from "../test/utils";
import { Shell } from "./App";

const MB = 1024 * 1024;

function tree(name: string | null, bytes: number, children: TreeNode[] = []): TreeNode {
  return {
    name,
    path: name === null ? null : `C:\\Users\\me\\${name}`,
    bytes,
    isDir: children.length > 0,
    merged: 0,
    children,
    hasMore: false,
  };
}

const plan = (destination: "recycleBin" | "permanent") => ({
  id: "p",
  items: [
    {
      categoryId: "npm",
      nameKey: "category.npm.name",
      path: null,
      mode: "contents",
      risk: "safe",
      bytes: GB,
      files: 10,
      destination,
      denied: 0,
      excludedCount: 0,
      itemCount: 1,
    },
  ],
  totalBytes: GB,
  destination,
  warnings: [{ code: "appRunning", categoryId: "npm", detail: "node" }],
  dryRun: false,
  expiresInSecs: 600,
});

const startupItems = [
  {
    id: "runUser:Spotify",
    name: "Spotify",
    source: "runUser",
    command: "C:\\Apps\\Spotify.exe",
    enabled: true,
    orphan: false,
    canToggle: true,
  },
  {
    id: "task:OneDrive",
    name: "\\OneDrive",
    source: "task",
    command: "C:\\Apps\\OneDrive.exe",
    enabled: true,
    orphan: true,
    canToggle: false,
  },
];

let failBackend = false;

function fail<T>(value: T): () => T | Promise<never> {
  return () => (failBackend ? commandError("internal", "boom") : value);
}

beforeEach(() => {
  failBackend = false;
  useLanguageStore.getState().setPreference("en");
  useCleanStore.getState().close();
  useScanStore.setState({
    status: "idle",
    results: [],
    progress: {},
    done: 0,
    total: 0,
    error: null,
    catalogErrors: [],
    selected: new Set(),
  });
  useLargeFilesStore.setState({ status: "idle", files: [], selected: new Set(), error: null });
  useNodeModulesStore.setState({ status: "idle", folders: [], selected: new Set(), error: null });
  useDuplicatesStore.setState({ status: "idle", groups: [], selected: new Set(), error: null });
  useSpaceLensStore.setState({ status: "idle", root: null, stack: [], error: null });
  mockBackend({
    get_disk_usage: () => ({ drive: "C:", totalBytes: 500 * GB, freeBytes: 125 * GB }),
    get_dry_run: () => ({ enabled: false, forcedByCli: false }),
    is_elevated: () => false,
    scan_categories: () => sampleResults(),
    find_large_files: fail({
      files: [
        {
          path: "C:\\Users\\me\\a.iso",
          bytes: 2 * GB,
          modifiedMs: Date.UTC(2026, 0, 5),
          accessedMs: null,
        },
      ],
      matched: 1,
      scannedFiles: 10,
      errors: 0,
    }),
    find_node_modules: fail({
      folders: [
        {
          path: "C:\\code\\old\\node_modules",
          project: "C:\\code\\old",
          bytes: GB,
          files: 40,
          lastUsedMs: Date.UTC(2025, 5, 1),
          stale: true,
        },
      ],
      errors: 0,
    }),
    find_duplicates: fail({
      groups: [
        {
          hash: "aa",
          bytes: 5 * MB,
          files: [
            { path: "C:\\Users\\me\\a.pdf", modifiedMs: Date.UTC(2025, 0, 1) },
            { path: "C:\\Users\\me\\b.pdf", modifiedMs: Date.UTC(2026, 0, 1) },
          ],
        },
      ],
      scannedFiles: 9,
      errors: 0,
    }),
    build_tree: () => ({
      root: {
        ...tree("me", 10 * GB, [tree("Videos", 6 * GB), tree(null, GB)]),
        path: "C:\\Users\\me",
      },
      errors: 0,
    }),
    get_recycle_bin: fail({ bytes: 2 * GB, items: 12 }),
    list_startup_items: fail(startupItems),
    build_clean_plan: () => plan("permanent"),
    list_category_children: () => ({ entries: [], others: 0 }),
  });
});

function open(channel: ChannelId) {
  useNavigation.setState({ channel });
  return renderWithProviders(<Shell />);
}

async function check() {
  await expectNoA11yViolations(document.body, { fullPage: true });
}

// Whole-shell axe runs are slow on a busy machine: allow more than the 5 s default.
describe("axe: every channel in its main states", { timeout: 30_000 }, () => {
  it("Smart Scan: idle, results", async () => {
    open("smartScan");
    await check();
    await userEvent.click(screen.getByRole("button", { name: "Analyze" }));
    await screen.findByText("Recoverable in total");
    await check();
  });

  it("Smart Scan: error", async () => {
    useScanStore.setState({ status: "error", error: "internal" });
    open("smartScan");
    await check();
  });

  it("category list: not analyzed, results, selection footer, clean dialog", async () => {
    open("system");
    await check();
    const results = sampleResults();
    useScanStore.setState({
      status: "done",
      results,
      selected: defaultSelection(results, false),
    });
    await screen.findByRole("button", { name: "Clean" });
    await check();
    await userEvent.click(screen.getByRole("button", { name: "Clean" }));
    await screen.findByRole("dialog");
    await check();
  });

  it("category list: empty group", async () => {
    useScanStore.setState({ status: "done", results: [], selected: new Set() });
    open("browsers");
    await check();
  });

  it("large files: idle, results", async () => {
    open("largeFiles");
    await check();
    await userEvent.click(screen.getByRole("button", { name: "Search" }));
    await screen.findByText("a.iso");
    await check();
  });

  it("large files: error", async () => {
    failBackend = true;
    open("largeFiles");
    await userEvent.click(screen.getByRole("button", { name: "Search" }));
    await screen.findByRole("button", { name: "Try again" });
    await check();
  });

  it("node_modules: idle, results", async () => {
    open("nodeModules");
    await check();
    await userEvent.click(screen.getByRole("button", { name: "Search" }));
    await screen.findByRole("button", { name: "Clean" });
    await check();
  });

  it("duplicates: idle, results", async () => {
    open("duplicates");
    await check();
    await userEvent.click(screen.getByRole("button", { name: "Search" }));
    await screen.findByText(/duplicate group/);
    await check();
  });

  it("disk map: idle, loading done", async () => {
    open("spaceLens");
    await check();
    await userEvent.click(screen.getByRole("button", { name: "User folder" }));
    await screen.findByRole("list", { name: "Contents of me" });
    await check();
  });

  it("startup: loaded, error", async () => {
    open("startup");
    await screen.findByRole("switch", { name: "Start Spotify with Windows" });
    await check();
  });

  it("startup: error", async () => {
    failBackend = true;
    open("startup");
    await screen.findByRole("button", { name: "Try again" });
    await check();
  });

  it("recycle bin: full, error", async () => {
    open("recycleBin");
    await screen.findByText("2 GB");
    await check();
  });

  it("recycle bin: error", async () => {
    failBackend = true;
    open("recycleBin");
    await screen.findByRole("button", { name: "Try again" });
    await check();
  });

  it("settings", async () => {
    mockBackend({
      get_disk_usage: () => ({ drive: "C:", totalBytes: 500 * GB, freeBytes: 125 * GB }),
      get_dry_run: () => ({ enabled: false, forcedByCli: false }),
    });
    open("settings");
    await screen.findByLabelText("Minimum size of a large file");
    await waitFor(() => {
      expect(screen.getByRole("checkbox", { name: "Simulation mode" })).toBeEnabled();
    });
    await check();
  });

  it("settings in Portuguese", async () => {
    useLanguageStore.getState().setPreference("pt-BR");
    open("settings");
    await screen.findByLabelText("Tamanho mínimo de arquivo grande");
    await check();
  });
});

describe("keyboard: app shell", () => {
  it("skip link moves focus to the main region", async () => {
    open("smartScan");
    await userEvent.tab();
    const skip = screen.getByRole("link", { name: "Skip to content" });
    expect(skip).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    expect(screen.getByRole("main")).toHaveFocus();
  });

  it("Ctrl+0 to Ctrl+9 reach the ten numbered channels", async () => {
    open("smartScan");
    const expected = [
      "Smart Scan",
      "System",
      "Development",
      "Apps and AI",
      "Browsers",
      "Large files",
      "node_modules",
      "Duplicates",
      "Disk map",
      "Startup",
    ];
    for (const [number, title] of expected.entries()) {
      await userEvent.keyboard(`{Control>}${String(number)}{/Control}`);
      expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(title);
    }
  });

  it("settings: help text is attached to its control and Restore keeps focus on a button", async () => {
    open("settings");
    const level = await screen.findByLabelText("Default scan level");
    expect(level).toHaveAccessibleDescription(/Level the Smart Scan screen starts with/);
    expect(screen.getByRole("checkbox", { name: "Detailed log" })).toHaveAccessibleDescription(
      /Records every deleted file/,
    );

    await userEvent.click(screen.getByRole("button", { name: "Restore defaults" }));
    expect(screen.getByRole("button", { name: "Cancel" })).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    expect(screen.getByRole("button", { name: "Restore defaults" })).toHaveFocus();
  });
});
