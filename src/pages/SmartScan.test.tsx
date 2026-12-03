import { emit } from "@tauri-apps/api/event";
import { act, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { useNavigation } from "../features/navigation/store";
import { defaultSelection, useScanStore } from "../features/scan/store";
import { useLanguageStore } from "../i18n";
import { SCAN_PROGRESS_EVENT } from "../lib/bindings";
import { category, sampleResults } from "../test/fixtures";
import { GB, commandError, mockBackend, renderWithProviders } from "../test/utils";
import { SmartScan } from "./SmartScan";

function resetStore() {
  useScanStore.setState({
    status: "idle",
    results: [],
    progress: {},
    done: 0,
    total: 0,
    error: null,
    catalogErrors: [],
    selected: new Set(),
    level: "simple",
  });
}

beforeEach(() => {
  resetStore();
  useNavigation.setState({ channel: "smartScan" });
  useLanguageStore.getState().setPreference("en");
});

describe("Smart Scan", () => {
  it("shows progress per category while scanning, then the total and one card per group", async () => {
    let finish: (value: unknown) => void = () => undefined;
    mockBackend({
      scan_categories: () =>
        new Promise((resolve) => {
          finish = resolve;
        }),
    });
    renderWithProviders(<SmartScan />);

    await userEvent.click(screen.getByRole("button", { name: "Analyze" }));
    expect(screen.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "0");

    await act(async () => {
      await emit(SCAN_PROGRESS_EVENT, {
        categoryId: "npm",
        bytes: 3 * GB,
        files: 5,
        done: 1,
        total: 4,
      });
    });
    expect(screen.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "25");
    expect(screen.getByText(/1 of 4 categories/)).toBeInTheDocument();
    expect(screen.getByText(/3 GB found so far/)).toBeInTheDocument();

    await act(async () => {
      finish(sampleResults());
      await Promise.resolve();
    });

    expect(await screen.findByText("7 GB")).toBeInTheDocument();
    for (const group of ["System", "Development", "Apps and AI", "Browsers"]) {
      expect(screen.getByRole("heading", { name: group })).toBeInTheDocument();
    }
  });

  it("links each group card to its channel", async () => {
    mockBackend({ scan_categories: () => sampleResults() });
    renderWithProviders(<SmartScan />);
    await userEvent.click(screen.getByRole("button", { name: "Analyze" }));
    await userEvent.click(await screen.findByRole("button", { name: "Review Development" }));
    expect(useNavigation.getState().channel).toBe("dev");
  });

  it("does not count empty categories in a group", async () => {
    mockBackend({ scan_categories: () => sampleResults() });
    renderWithProviders(<SmartScan />);
    await userEvent.click(screen.getByRole("button", { name: "Analyze" }));
    const browsers = (await screen.findByRole("heading", { name: "Browsers" })).closest("section");
    expect(within(browsers as HTMLElement).getByText("1 category with files")).toBeInTheDocument();
  });

  it("shows the error with a retry button", async () => {
    mockBackend({
      scan_categories: () => commandError("environment", "missing profile variables"),
    });
    renderWithProviders(<SmartScan />);
    await userEvent.click(screen.getByRole("button", { name: "Analyze" }));
    expect(
      await screen.findByText("Could not read the folders of your Windows profile."),
    ).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Try again" })).toBeInTheDocument();
  });

  it("returns to the start screen when the scan is cancelled", async () => {
    mockBackend({
      scan_categories: () => commandError("cancelled"),
    });
    renderWithProviders(<SmartScan />);
    await userEvent.click(screen.getByRole("button", { name: "Analyze" }));
    expect(await screen.findByRole("button", { name: "Analyze" })).toBeInTheDocument();
  });
});

describe("exclusions made in a category list", () => {
  it("are subtracted from the footer total, never below zero", () => {
    const results = sampleResults();
    const entry = (path: string, bytes: number) => ({
      path,
      name: path,
      isDir: true,
      bytes,
      files: 1,
      modifiedMs: null,
    });
    const ready = (bytes: number) => ({
      status: "ready" as const,
      data: { entries: [entry("a", bytes)], othersCount: 0, othersBytes: 0 },
    });
    useScanStore.setState({
      status: "done",
      results,
      selected: new Set(["npm"]),
      children: { npm: ready(GB) },
      excluded: { npm: new Set(["a"]) },
    });
    renderWithProviders(<SmartScan />);
    // npm is 3 GB: 1 GB is left out.
    expect(screen.getByText(/Selected:/).closest("p")).toHaveTextContent("Selected: 2 GB (1 item)");

    act(() => {
      useScanStore.setState({ children: { npm: ready(5 * GB) } });
    });
    expect(screen.getByText(/Selected:/).closest("p")).toHaveTextContent("Selected: 0 B (1 item)");
    useScanStore.setState({ children: {}, excluded: {} });
  });
});

describe("default selection", () => {
  it("checks recommended categories with data and never an advanced one", () => {
    const results = sampleResults();
    expect([...defaultSelection(results, false)].sort()).toEqual(["chrome", "npm", "user-temp"]);
    // Even elevated, an advanced category stays unchecked.
    expect(defaultSelection(results, true).has("windows-temp")).toBe(false);
  });

  it("still leaves non-advanced admin categories out unless elevated", () => {
    const results = [category({ id: "x", requiresAdmin: true, risk: "caution" })];
    expect(defaultSelection(results, false).size).toBe(0);
    expect(defaultSelection(results, true).has("x")).toBe(true);
  });
});

describe("scan level", () => {
  it("starts from the store level and passes the chosen level to the scan", async () => {
    const levels: unknown[] = [];
    useScanStore.setState({ level: "medium" });
    mockBackend({
      scan_categories: (args) => {
        levels.push(args.level);
        return sampleResults();
      },
    });
    renderWithProviders(<SmartScan />);

    expect(screen.getByRole("radio", { name: /Medium/ })).toBeChecked();
    await userEvent.click(screen.getByRole("radio", { name: /Complete/ }));
    await userEvent.click(screen.getByRole("button", { name: "Analyze" }));
    await screen.findByText("7 GB");
    expect(levels).toEqual(["complete"]);
  });

  it("shows a risk badge on the results", async () => {
    mockBackend({ scan_categories: () => sampleResults() });
    renderWithProviders(<SmartScan />);
    await userEvent.click(screen.getByRole("button", { name: "Analyze" }));
    await screen.findByText("7 GB");
    expect(screen.getAllByText("Safe").length).toBeGreaterThan(0);
  });
});
