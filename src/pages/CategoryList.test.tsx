import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { Shell } from "../app/App";
import { HOLD_MS } from "../components/HoldButton";
import { useCleanStore } from "../features/clean/store";
import { useNavigation } from "../features/navigation/store";
import { defaultSelection, useScanStore } from "../features/scan/store";
import { useLanguageStore } from "../i18n";
import { sampleResults } from "../test/fixtures";
import { GB, commandError, mockBackend, renderWithProviders } from "../test/utils";

const plan = {
  id: "plan-1",
  items: [
    {
      categoryId: "npm",
      nameKey: "category.npm.name",
      path: null,
      mode: "contents",
      risk: "safe",
      bytes: 3 * GB,
      files: 10,
      destination: "permanent",
      denied: 0,
      excludedCount: 0,
      itemCount: 2,
    },
  ],
  totalBytes: 3 * GB,
  destination: "permanent",
  warnings: [{ code: "appRunning", categoryId: "npm", detail: "node" }],
  dryRun: false,
  expiresInSecs: 600,
};

const report = {
  planId: "plan-1",
  freedBytes: 3 * GB,
  recycledBytes: 0,
  freeSpaceDelta: 3 * GB,
  deleted: 1200,
  skipped: [
    {
      categoryId: "npm",
      path: "C:\\Users\\me\\AppData\\Local\\npm-cache\\_cacache\\lock",
      kind: "locked",
      message: "sharing violation",
    },
  ],
  skippedTotal: 1,
  dryRun: false,
  cancelled: false,
  categories: ["npm"],
  destination: "permanent",
};

let calls: { cmd: string; args: Record<string, unknown> }[] = [];

beforeEach(() => {
  calls = [];
  useLanguageStore.getState().setPreference("en");
  const results = sampleResults();
  useScanStore.setState({
    status: "done",
    results,
    selected: defaultSelection(results, false),
    progress: {},
    error: null,
    catalogErrors: [],
  });
  useCleanStore.getState().close();
  useScanStore.setState({ expanded: new Set(), children: {}, excluded: {} });
  useNavigation.setState({ channel: "dev" });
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
      freeBytes: 100 * GB,
    }),
    get_dry_run: record("get_dry_run", { enabled: false, forcedByCli: false }),
    build_clean_plan: record("build_clean_plan", plan),
    execute_clean_plan: record("execute_clean_plan", report),
    scan_categories: record("scan_categories", sampleResults()),
    list_category_children: record("list_category_children", childrenOf()),
  });
});

describe("category list", () => {
  it("lists the group's categories largest first with notes and warnings", () => {
    renderWithProviders(<Shell />);
    const list = screen.getByRole("list", { name: "Development" });
    const rows = within(list).getAllByRole("listitem");
    expect(
      rows.map((r) => within(r).getAllByRole("checkbox")[0]?.getAttribute("aria-label")),
    ).toEqual(["npm cache", "NuGet packages"]);
    expect(within(rows[1] as HTMLElement).getByText(/Review first/)).toBeInTheDocument();
    expect(screen.getByRole("checkbox", { name: "npm cache" })).toBeChecked();
    expect(screen.getByRole("checkbox", { name: "NuGet packages" })).not.toBeChecked();
  });

  it("shows a risk badge with text on each category", () => {
    renderWithProviders(<Shell />);
    const list = screen.getByRole("list", { name: "Development" });
    const rows = within(list).getAllByRole("listitem");
    expect(within(rows[0] as HTMLElement).getByText("Safe")).toBeInTheDocument();
    expect(within(rows[1] as HTMLElement).getByText("Caution")).toBeInTheDocument();
    act(() => {
      useNavigation.setState({ channel: "system" });
    });
    expect(screen.getByText("Advanced")).toBeInTheDocument();
  });

  it("marks admin-only and blocked categories", () => {
    useNavigation.setState({ channel: "system" });
    renderWithProviders(<Shell />);
    expect(screen.getByRole("img", { name: "Needs administrator rights." })).toBeInTheDocument();
    act(() => {
      useNavigation.setState({ channel: "apps" });
    });
    expect(
      screen.getByRole("img", { name: "Code is open: files in use will be skipped." }),
    ).toBeInTheDocument();
  });

  it("updates the footer when the selection changes, including select all", async () => {
    renderWithProviders(<Shell />);
    const summary = () => screen.getByText(/Selected:/).closest("p");
    expect(summary()).toHaveTextContent("Selected: 3 GB (1 item) · Destination: Permanent");

    await userEvent.click(screen.getByRole("checkbox", { name: "NuGet packages" }));
    expect(summary()).toHaveTextContent("Selected: 4 GB (2 items)");

    const all = screen.getByRole("checkbox", { name: "Select all" });
    expect(all).toBeChecked();
    await userEvent.click(all);
    expect(summary()).toHaveTextContent("Selected: 0 B (0 items)");
    expect(screen.getByRole("button", { name: "Clean" })).toBeDisabled();
  });

  it("asks to analyze first when there is no scan", () => {
    useScanStore.setState({ status: "idle", results: [] });
    renderWithProviders(<Shell />);
    expect(screen.getByText("Not analyzed yet")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Analyze" })).toBeInTheDocument();
  });
});

const INDEX_PATH = "C:\\cache\\index";

function childrenOf(count = 2) {
  return {
    entries: [
      {
        path: INDEX_PATH,
        name: "index",
        isDir: true,
        bytes: 2 * GB,
        files: 5,
        modifiedMs: Date.UTC(2026, 0, 15, 12),
      },
      {
        path: "C:\\cache\\content",
        name: "content",
        isDir: true,
        bytes: GB,
        files: 5,
        modifiedMs: null,
      },
    ],
    othersCount: count,
    othersBytes: 1024,
  };
}

describe("category children", () => {
  it("expands lazily, lists children and shows the others row", async () => {
    renderWithProviders(<Shell />);
    expect(calls.some((c) => c.cmd === "list_category_children")).toBe(false);
    const toggle = screen.getByRole("button", { name: "Show contents of npm cache" });
    expect(toggle).toHaveAttribute("aria-expanded", "false");
    await userEvent.click(toggle);

    const group = await screen.findByRole("group", { name: "Contents of npm cache" });
    expect(calls.find((c) => c.cmd === "list_category_children")?.args).toEqual({
      categoryId: "npm",
    });
    expect(within(group).getByRole("checkbox", { name: "index" })).toBeChecked();
    expect(within(group).getByText("Others (2 items)")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Hide contents of npm cache" })).toHaveAttribute(
      "aria-expanded",
      "true",
    );
    // Only Contents-mode categories with something to clean expand.
    expect(screen.getAllByRole("button", { name: /^Show contents of/ })).toHaveLength(1);
  });

  it("unchecking a child makes the category indeterminate and sends the exclusion", async () => {
    renderWithProviders(<Shell />);
    await userEvent.click(screen.getByRole("button", { name: "Show contents of npm cache" }));
    const group = await screen.findByRole("group", { name: "Contents of npm cache" });
    await userEvent.click(within(group).getByRole("checkbox", { name: "index" }));

    const category = screen.getByRole<HTMLInputElement>("checkbox", { name: "npm cache" });
    expect(category.indeterminate).toBe(true);
    expect(category).toBeChecked();
    expect(screen.getByText(/Selected:/).closest("p")).toHaveTextContent("Selected: 1 GB (1 item)");

    await userEvent.click(screen.getByRole("button", { name: "Clean" }));
    await screen.findByRole("dialog", { name: "Confirm cleanup" });
    expect(calls.find((c) => c.cmd === "build_clean_plan")?.args).toEqual({
      selection: {
        categories: ["npm"],
        excludedPaths: [{ categoryId: "npm", path: INDEX_PATH }],
      },
    });
  });

  it("unchecking the category clears the exclusions", async () => {
    renderWithProviders(<Shell />);
    await userEvent.click(screen.getByRole("button", { name: "Show contents of npm cache" }));
    const group = await screen.findByRole("group", { name: "Contents of npm cache" });
    await userEvent.click(within(group).getByRole("checkbox", { name: "index" }));
    await userEvent.click(screen.getByRole("checkbox", { name: "npm cache" }));
    expect(useScanStore.getState().excluded).toEqual({});
    expect(within(group).getByRole("checkbox", { name: "index" })).toBeDisabled();

    await userEvent.click(screen.getByRole("checkbox", { name: "npm cache" }));
    expect(
      screen.getByRole<HTMLInputElement>("checkbox", { name: "npm cache" }).indeterminate,
    ).toBe(false);
    expect(within(group).getByRole("checkbox", { name: "index" })).toBeChecked();
  });

  it("links the expand button to its panel", async () => {
    renderWithProviders(<Shell />);
    const toggle = screen.getByRole("button", { name: "Show contents of npm cache" });
    expect(toggle).not.toHaveAttribute("aria-controls");
    await userEvent.click(toggle);
    const hide = screen.getByRole("button", { name: "Hide contents of npm cache" });
    const panelId = hide.getAttribute("aria-controls") ?? "";
    expect(panelId).not.toBe("");
    const group = await screen.findByRole("group", { name: "Contents of npm cache" });
    expect(group.closest(`[id="${panelId}"]`)).not.toBeNull();
  });

  it("unchecks the category when every child is left out", async () => {
    mockBackend({
      get_disk_usage: () => ({ drive: "C:", totalBytes: 500 * GB, freeBytes: 100 * GB }),
      get_dry_run: () => ({ enabled: false, forcedByCli: false }),
      list_category_children: () => childrenOf(0),
    });
    renderWithProviders(<Shell />);
    await userEvent.click(screen.getByRole("button", { name: "Show contents of npm cache" }));
    const group = await screen.findByRole("group", { name: "Contents of npm cache" });
    await userEvent.click(within(group).getByRole("checkbox", { name: "index" }));
    expect(screen.getByRole("checkbox", { name: "npm cache" })).toBeChecked();
    await userEvent.click(within(group).getByRole("checkbox", { name: "content" }));
    expect(screen.getByRole("checkbox", { name: "npm cache" })).not.toBeChecked();
    expect(useScanStore.getState().excluded).toEqual({});
  });

  it("keeps the category checked when children hidden under others remain", async () => {
    renderWithProviders(<Shell />);
    await userEvent.click(screen.getByRole("button", { name: "Show contents of npm cache" }));
    const group = await screen.findByRole("group", { name: "Contents of npm cache" });
    await userEvent.click(within(group).getByRole("checkbox", { name: "index" }));
    await userEvent.click(within(group).getByRole("checkbox", { name: "content" }));
    expect(screen.getByRole("checkbox", { name: "npm cache" })).toBeChecked();
  });

  it("explains a stale exclusion instead of cleaning", async () => {
    mockBackend({
      get_disk_usage: () => ({ drive: "C:", totalBytes: 500 * GB, freeBytes: 100 * GB }),
      get_dry_run: () => ({ enabled: false, forcedByCli: false }),
      build_clean_plan: () => commandError("exclusionMismatch"),
    });
    renderWithProviders(<Shell />);
    await userEvent.click(screen.getByRole("button", { name: "Clean" }));
    expect(await screen.findByText(/Analyze again and review your selection/)).toBeInTheDocument();
  });

  it("shows an error with a retry", async () => {
    let attempts = 0;
    mockBackend({
      get_disk_usage: () => ({ drive: "C:", totalBytes: 500 * GB, freeBytes: 100 * GB }),
      get_dry_run: () => ({ enabled: false, forcedByCli: false }),
      list_category_children: () => {
        attempts += 1;
        return attempts === 1 ? commandError("internal") : childrenOf(0);
      },
    });
    renderWithProviders(<Shell />);
    await userEvent.click(screen.getByRole("button", { name: "Show contents of npm cache" }));
    expect(await screen.findByText("Could not list the contents.")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByRole("group", { name: "Contents of npm cache" })).toBeInTheDocument();
    expect(attempts).toBe(2);
  });

  it("starts without exclusions after a new scan", async () => {
    useScanStore.setState({
      expanded: new Set(["npm"]),
      excluded: { npm: new Set(["C:\\x"]) },
    });
    await useScanStore.getState().startScan();
    expect(useScanStore.getState().excluded).toEqual({});
    expect(useScanStore.getState().expanded.size).toBe(0);
  });
});

describe("clean flow", () => {
  it("builds a plan from the selection, requires a hold, and reports the result", async () => {
    renderWithProviders(<Shell />);
    await userEvent.click(screen.getByRole("button", { name: "Clean" }));

    const dialog = await screen.findByRole("dialog", { name: "Confirm cleanup" });
    expect(calls.find((c) => c.cmd === "build_clean_plan")?.args).toEqual({
      selection: { categories: ["npm"] },
    });
    expect(within(dialog).getByText(/will be deleted permanently/)).toBeInTheDocument();
    expect(within(dialog).getByText(/node is open/)).toBeInTheDocument();

    const hold = within(dialog).getByRole("button", { name: "Hold to delete permanently" });
    await userEvent.click(hold);
    expect(calls.some((c) => c.cmd === "execute_clean_plan")).toBe(false);

    fireEvent.pointerDown(hold);
    await act(async () => {
      await new Promise((r) => setTimeout(r, HOLD_MS + 50));
    });

    const result = await screen.findByRole("dialog", { name: "Cleanup finished" });
    expect(calls.find((c) => c.cmd === "execute_clean_plan")?.args).toEqual({ planId: "plan-1" });
    expect(within(result).getByText("3 GB freed")).toBeInTheDocument();
    expect(within(result).getByText("1,200 files removed")).toBeInTheDocument();
    expect(within(result).getByText("1 item skipped")).toBeInTheDocument();
    expect(within(result).getByText("In use by another program")).toBeInTheDocument();

    const scans = calls.filter((c) => c.cmd === "scan_categories").length;
    await userEvent.click(within(result).getByRole("button", { name: "Done" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    await waitFor(() => {
      expect(calls.filter((c) => c.cmd === "scan_categories").length).toBe(scans + 1);
    });
  });

  it("Esc closes the confirmation without cleaning", async () => {
    renderWithProviders(<Shell />);
    await userEvent.click(screen.getByRole("button", { name: "Clean" }));
    await screen.findByRole("dialog", { name: "Confirm cleanup" });
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(calls.some((c) => c.cmd === "execute_clean_plan")).toBe(false);
  });

  it("labels simulations and uses a plain button for the Recycle Bin", async () => {
    const onExecute = vi.fn(() => ({ ...report, dryRun: true, destination: "recycleBin" }));
    mockBackend({
      get_disk_usage: () => ({ drive: "C:", totalBytes: 500 * GB, freeBytes: 100 * GB }),
      get_dry_run: () => ({ enabled: true, forcedByCli: false }),
      build_clean_plan: () => ({
        ...plan,
        destination: "recycleBin",
        dryRun: true,
        warnings: [],
        items: plan.items.map((i) => ({ ...i, destination: "recycleBin" })),
      }),
      execute_clean_plan: onExecute,
    });
    renderWithProviders(<Shell />);
    await userEvent.click(screen.getByRole("button", { name: "Clean" }));
    const dialog = await screen.findByRole("dialog", { name: "Confirm cleanup" });
    expect(
      within(dialog).getByText("Simulation mode: nothing will be deleted."),
    ).toBeInTheDocument();
    await userEvent.click(within(dialog).getByRole("button", { name: "Simulate" }));
    const result = await screen.findByRole("dialog", { name: "Simulation finished" });
    expect(within(result).getByText("3 GB would be freed")).toBeInTheDocument();
    expect(onExecute).toHaveBeenCalledTimes(1);
  });
});

describe("administrator rights", () => {
  function backend(elevated: boolean, relaunch: () => unknown) {
    mockBackend({
      get_disk_usage: () => ({ drive: "C:", totalBytes: 500 * GB, freeBytes: 100 * GB }),
      get_dry_run: () => ({ enabled: false, forcedByCli: false }),
      is_elevated: () => elevated,
      relaunch_as_admin: relaunch,
    });
  }

  it("offers to reopen as administrator in groups with admin-only categories", async () => {
    const relaunch = vi.fn(() => null);
    backend(false, relaunch);
    useNavigation.setState({ channel: "system" });
    renderWithProviders(<Shell />);
    await userEvent.click(await screen.findByRole("button", { name: "Reopen as administrator" }));
    expect(relaunch).toHaveBeenCalledTimes(1);
  });

  it("stays quiet when the UAC prompt is declined", async () => {
    backend(false, () => commandError("cancelled"));
    useNavigation.setState({ channel: "system" });
    renderWithProviders(<Shell />);
    await userEvent.click(await screen.findByRole("button", { name: "Reopen as administrator" }));
    expect(screen.queryByText("Could not reopen as administrator.")).not.toBeInTheDocument();
  });

  it("is hidden when already elevated or the group has no admin-only category", async () => {
    backend(true, vi.fn());
    useNavigation.setState({ channel: "system" });
    renderWithProviders(<Shell />);
    await waitFor(() => {
      expect(screen.getByRole("list", { name: "System" })).toBeInTheDocument();
    });
    expect(
      screen.queryByRole("button", { name: "Reopen as administrator" }),
    ).not.toBeInTheDocument();
    act(() => {
      useNavigation.setState({ channel: "dev" });
    });
    expect(
      screen.queryByRole("button", { name: "Reopen as administrator" }),
    ).not.toBeInTheDocument();
  });

  it("keeps advanced admin-only categories unchecked even when elevated", async () => {
    mockBackend({ scan_categories: () => sampleResults(), is_elevated: () => true });
    await useScanStore.getState().startScan();
    expect(useScanStore.getState().selected.has("windows-temp")).toBe(false);
  });
});
