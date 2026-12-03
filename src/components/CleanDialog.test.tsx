import { act, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import { useCleanStore } from "../features/clean/store";
import { useLanguageStore } from "../i18n";
import type { CleanProgress_Serialize, PlanItemSummary_Serialize } from "../lib/bindings";
import { renderWithProviders } from "../test/utils";
import { CleanDialog } from "./CleanDialog";

function progress(overrides: Partial<CleanProgress_Serialize>): CleanProgress_Serialize {
  return {
    categoryId: null,
    nameKey: null,
    currentName: null,
    step: "deleting",
    done: 0,
    total: 3,
    freedBytes: 0,
    bytesDone: 0,
    bytesTotal: 1000,
    filesDone: 0,
    ...overrides,
  };
}

function startCleaning(value: CleanProgress_Serialize | null, changedAgoMs = 0) {
  const now = Date.now();
  useCleanStore.setState({
    phase: "cleaning",
    progress: value,
    startedAt: now - 65_000,
    changedAt: now - changedAgoMs,
  });
}

beforeEach(() => {
  useLanguageStore.getState().setPreference("en");
  useCleanStore.getState().close();
});

describe("CleanDialog while cleaning", () => {
  it("is indeterminate before the first event", () => {
    startCleaning(null);
    renderWithProviders(<CleanDialog />);
    expect(screen.getByRole("progressbar")).not.toHaveAttribute("aria-valuenow");
    expect(screen.getByText("Deleting files…")).toBeInTheDocument();
  });

  it("shows the bar by bytes, the current item, files and elapsed time", () => {
    startCleaning(
      progress({
        currentName: "Cache",
        bytesDone: 250,
        filesDone: 1234,
        freedBytes: 2048,
      }),
    );
    renderWithProviders(<CleanDialog />);
    expect(screen.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "25");
    expect(screen.getByText("Deleting: Cache")).toBeInTheDocument();
    expect(screen.getByText("1,234 files removed")).toBeInTheDocument();
    expect(screen.getByText("2 KB freed so far")).toBeInTheDocument();
    expect(screen.getByText(/Elapsed time: 1:0\d/)).toBeInTheDocument();
  });

  it("describes steps that cannot be measured and goes indeterminate", () => {
    startCleaning(progress({ step: "emptyingBin", bytesDone: 500 }));
    renderWithProviders(<CleanDialog />);
    expect(screen.getByText("Emptying the Recycle Bin…")).toBeInTheDocument();
    expect(screen.getByRole("progressbar")).not.toHaveAttribute("aria-valuenow");
  });

  it("goes indeterminate when nothing changed for two seconds", () => {
    startCleaning(progress({ currentName: "Cache", bytesDone: 500 }), 2500);
    renderWithProviders(<CleanDialog />);
    expect(screen.getByRole("progressbar")).not.toHaveAttribute("aria-valuenow");
  });

  it("recovers a determinate bar when progress moves again", () => {
    startCleaning(progress({ bytesDone: 500 }), 2500);
    renderWithProviders(<CleanDialog />);
    act(() => {
      startCleaning(progress({ bytesDone: 600 }));
    });
    expect(screen.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "60");
  });
});

function planItem(overrides: Partial<PlanItemSummary_Serialize>): PlanItemSummary_Serialize {
  return {
    categoryId: "npm",
    nameKey: "category.npm.name",
    path: null,
    mode: "contents",
    risk: "safe",
    bytes: 1000,
    files: 3,
    destination: "permanent",
    denied: 0,
    excludedCount: 0,
    itemCount: 3,
    ...overrides,
  };
}

function confirmPlan(items: PlanItemSummary_Serialize[]) {
  useCleanStore.setState({
    phase: "confirm",
    plan: {
      id: "p1",
      items,
      totalBytes: items.reduce((sum, i) => sum + i.bytes, 0),
      destination: "permanent",
      warnings: [],
      dryRun: false,
      expiresInSecs: 300,
    },
  });
}

describe("CleanDialog confirmation", () => {
  it("shows how many items of a category are included when some were left out", () => {
    confirmPlan([planItem({ excludedCount: 3, itemCount: 12 })]);
    renderWithProviders(<CleanDialog />);
    expect(screen.getByText(/9 of 12 items/)).toBeInTheDocument();
  });

  it("does not mention counts when nothing was left out", () => {
    confirmPlan([planItem({})]);
    renderWithProviders(<CleanDialog />);
    expect(screen.queryByText(/ of 3 items/)).not.toBeInTheDocument();
  });

  it("shows a risk badge per row and no advanced warning for safe items", () => {
    confirmPlan([
      planItem({}),
      planItem({ categoryId: "nuget", nameKey: "category.nuget.name", risk: "caution" }),
    ]);
    renderWithProviders(<CleanDialog />);
    expect(screen.getByText("Safe")).toBeInTheDocument();
    expect(screen.getByText("Caution")).toBeInTheDocument();
    expect(screen.queryByText(/advanced items/)).not.toBeInTheDocument();
  });

  it("warns prominently when an advanced item is selected", () => {
    confirmPlan([
      planItem({}),
      planItem({
        categoryId: "windows-update",
        nameKey: "category.windowsUpdate.name",
        risk: "advanced",
      }),
    ]);
    renderWithProviders(<CleanDialog />);
    expect(screen.getByText("Advanced")).toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent(/advanced items/);
  });

  it("shows no badge for items the user picked by hand", () => {
    confirmPlan([planItem({ categoryId: null, nameKey: null, path: "C:\big.iso", risk: null })]);
    renderWithProviders(<CleanDialog />);
    expect(screen.queryByText("Safe")).not.toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });
});
