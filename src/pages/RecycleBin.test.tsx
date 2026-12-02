import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { Shell } from "../app/App";
import { useCleanStore } from "../features/clean/store";
import { useNavigation } from "../features/navigation/store";
import { useLanguageStore } from "../i18n";
import { GB, mockBackend, renderWithProviders } from "../test/utils";

let calls: { cmd: string; args: Record<string, unknown> }[] = [];

function setup(bin: { bytes: number; items: number }) {
  mockBackend({
    get_disk_usage: () => ({ drive: "C:", totalBytes: 500 * GB, freeBytes: 9 * GB }),
    get_dry_run: () => ({ enabled: false, forcedByCli: false }),
    get_recycle_bin: () => bin,
    build_clean_plan: (args) => {
      calls.push({ cmd: "build_clean_plan", args });
      return {
        id: "p",
        items: [],
        totalBytes: bin.bytes,
        destination: "permanent",
        warnings: [],
        dryRun: false,
        expiresInSecs: 600,
      };
    },
  });
}

beforeEach(() => {
  calls = [];
  useLanguageStore.getState().setPreference("en");
  useCleanStore.getState().close();
  useNavigation.setState({ channel: "recycleBin" });
});

describe("recycle bin", () => {
  it("shows size and item count and empties through a permanent clean plan", async () => {
    setup({ bytes: 2 * GB, items: 1234 });
    renderWithProviders(<Shell />);

    expect(await screen.findByText("2 GB")).toBeInTheDocument();
    expect(screen.getByText("1,234 items in the Recycle Bin")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Empty Recycle Bin" }));

    await screen.findByRole("dialog");
    expect(calls[0]?.args).toEqual({ selection: { categories: ["recycle-bin"] } });
    // Permanent: the dialog asks for a hold, not a single click.
    expect(screen.getByTestId("hold-progress")).toBeInTheDocument();
  });

  it("offers nothing to empty when the bin is empty", async () => {
    setup({ bytes: 0, items: 0 });
    renderWithProviders(<Shell />);
    expect(await screen.findByText("The Recycle Bin is empty")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Empty Recycle Bin" })).not.toBeInTheDocument();
  });
});
