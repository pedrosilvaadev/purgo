import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { Shell } from "../app/App";
import { useCleanStore } from "../features/clean/store";
import { useNavigation } from "../features/navigation/store";
import { DEFAULT_AGE_DAYS, useNodeModulesStore } from "../features/nodeModules/store";
import { useLanguageStore } from "../i18n";
import { GB, mockBackend, renderWithProviders } from "../test/utils";

const folders = [
  {
    path: "C:\\Users\\me\\code\\old-site\\node_modules",
    project: "C:\\Users\\me\\code\\old-site",
    bytes: GB,
    files: 40000,
    lastUsedMs: Date.UTC(2025, 5, 1),
    stale: true,
  },
  {
    path: "C:\\Users\\me\\code\\current\\node_modules",
    project: "C:\\Users\\me\\code\\current",
    bytes: 2 * GB,
    files: 80000,
    lastUsedMs: Date.UTC(2026, 10, 30),
    stale: false,
  },
];

let calls: { cmd: string; args: Record<string, unknown> }[] = [];

beforeEach(() => {
  calls = [];
  useLanguageStore.getState().setPreference("en");
  useNodeModulesStore.setState({
    status: "idle",
    minAgeDays: DEFAULT_AGE_DAYS,
    folders: [],
    selected: new Set(),
    progress: null,
    error: null,
  });
  useCleanStore.getState().close();
  useNavigation.setState({ channel: "nodeModules" });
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
    find_node_modules: record("find_node_modules", { folders, errors: 0 }),
    build_clean_plan: record("build_clean_plan", {
      id: "p",
      items: [
        {
          categoryId: null,
          nameKey: null,
          path: folders[0]?.path,
          mode: null,
          risk: null,
          bytes: GB,
          files: 40000,
          destination: "permanent",
          denied: 0,
        },
      ],
      totalBytes: GB,
      destination: "permanent",
      warnings: [],
      dryRun: false,
      expiresInSecs: 600,
    }),
  });
});

describe("node_modules", () => {
  it("lists every project and checks only the stale ones", async () => {
    renderWithProviders(<Shell />);
    await userEvent.selectOptions(screen.getByRole("combobox", { name: "Unused for" }), "90");
    await userEvent.click(screen.getByRole("button", { name: "Search" }));

    const list = await screen.findByRole("list", { name: "node_modules" });
    expect(calls.find((c) => c.cmd === "find_node_modules")?.args).toEqual({ minAgeDays: 90 });
    expect(within(list).getByRole("checkbox", { name: "old-site" })).toBeChecked();
    expect(within(list).getByRole("checkbox", { name: "current" })).not.toBeChecked();
    expect(screen.getByText(/run pnpm install/)).toBeInTheDocument();
    expect(screen.getByText(/Selected:/).closest("p")).toHaveTextContent(
      "Selected: 1 GB (1 item) · Destination: Permanent",
    );
  });

  it("deletes the checked folders permanently, with the hold confirmation", async () => {
    renderWithProviders(<Shell />);
    await userEvent.click(screen.getByRole("button", { name: "Search" }));
    await screen.findByRole("list", { name: "node_modules" });
    await userEvent.click(screen.getByRole("button", { name: "Clean" }));

    const dialog = await screen.findByRole("dialog", { name: "Confirm cleanup" });
    expect(calls.find((c) => c.cmd === "build_clean_plan")?.args).toEqual({
      selection: { items: [{ path: folders[0]?.path, kind: "nodeModules" }] },
    });
    expect(
      within(dialog).getByRole("button", { name: "Hold to delete permanently" }),
    ).toBeInTheDocument();
  });
});
