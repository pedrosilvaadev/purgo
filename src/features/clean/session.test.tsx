import { screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import { DiskHeader } from "../../components/DiskHeader";
import { useLanguageStore } from "../../i18n";
import { GB, mockBackend, renderWithProviders } from "../../test/utils";
import { useCleanStore } from "./store";

function report(overrides: Record<string, unknown>) {
  return {
    planId: "p",
    freedBytes: 0,
    recycledBytes: 0,
    deleted: 1,
    skipped: [],
    skippedTotal: 0,
    dryRun: false,
    cancelled: false,
    categories: [],
    destination: "permanent",
    ...overrides,
  };
}

async function run(result: Record<string, unknown>) {
  mockBackend({
    build_clean_plan: () => ({
      id: "p",
      items: [],
      totalBytes: 0,
      destination: "permanent",
      warnings: [],
      dryRun: false,
      expiresInSecs: 600,
    }),
    execute_clean_plan: () => report(result),
  });
  await useCleanStore.getState().prepare({ categories: ["recycle-bin"] });
  await useCleanStore.getState().confirm();
}

beforeEach(() => {
  useLanguageStore.getState().setPreference("en");
  useCleanStore.getState().close();
  useCleanStore.setState({ session: { freedBytes: 0, recycledBytes: 0 } });
});

describe("session totals", () => {
  it("sums two real cleans", async () => {
    await run({ freedBytes: 100, recycledBytes: 10 });
    await run({ freedBytes: 50, recycledBytes: 5 });
    expect(useCleanStore.getState().session).toEqual({ freedBytes: 150, recycledBytes: 15 });
  });

  it("ignores dry runs", async () => {
    await run({ dryRun: true, freedBytes: 100, recycledBytes: 10 });
    expect(useCleanStore.getState().session).toEqual({ freedBytes: 0, recycledBytes: 0 });
  });

  it("counts what a cancelled real run freed", async () => {
    await run({ cancelled: true, freedBytes: 70 });
    expect(useCleanStore.getState().session.freedBytes).toBe(70);
  });
});

describe("DiskHeader session line", () => {
  function renderHeader() {
    mockBackend({
      get_disk_usage: () => ({ drive: "C:", totalBytes: 500 * GB, freeBytes: 9 * GB }),
    });
    renderWithProviders(<DiskHeader />);
  }

  it("is hidden while nothing was cleaned", async () => {
    renderHeader();
    await screen.findByRole("meter");
    expect(screen.queryByText(/Cleaned this session/)).not.toBeInTheDocument();
  });

  it("shows the total once something was cleaned", async () => {
    useCleanStore.setState({ session: { freedBytes: 2 * GB, recycledBytes: 1 * GB } });
    renderHeader();
    expect(await screen.findByText("Cleaned this session: 3 GB")).toBeInTheDocument();
  });
});
