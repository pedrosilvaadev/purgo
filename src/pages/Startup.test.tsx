import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { Shell } from "../app/App";
import { useNavigation } from "../features/navigation/store";
import { useLanguageStore } from "../i18n";
import type { StartupItem } from "../lib/bindings";
import { GB, mockBackend, renderWithProviders } from "../test/utils";

function item(over: Partial<StartupItem> & Pick<StartupItem, "name" | "source">): StartupItem {
  return {
    id: `${over.source}:${over.name}`,
    command: `C:\\Apps\\${over.name}.exe`,
    enabled: true,
    orphan: false,
    canToggle: true,
    ...over,
  };
}

const items: StartupItem[] = [
  item({ name: "Spotify", source: "runUser" }),
  item({ name: "Gone", source: "runUser", orphan: true, enabled: false }),
  item({ name: "Vendor", source: "runMachine", canToggle: false }),
  item({ name: "\\OneDrive", source: "task", canToggle: false }),
];

let calls: Record<string, unknown>[] = [];

function setup(simulated = false) {
  mockBackend({
    get_disk_usage: () => ({ drive: "C:", totalBytes: 500 * GB, freeBytes: 9 * GB }),
    get_dry_run: () => ({ enabled: simulated, forcedByCli: false }),
    is_elevated: () => false,
    list_startup_items: () => items,
    set_startup_enabled: (args) => {
      calls.push(args);
      return {
        items: items.map((i) =>
          !simulated && i.id === args.id ? { ...i, enabled: args.enabled as boolean } : i,
        ),
        simulated,
      };
    },
  });
}

beforeEach(() => {
  calls = [];
  useLanguageStore.getState().setPreference("en");
  useNavigation.setState({ channel: "startup" });
});

describe("startup items", () => {
  it("groups items by source and marks orphans and read-only entries", async () => {
    setup();
    renderWithProviders(<Shell />);

    expect(await screen.findByText("4 items start with Windows · 3 enabled")).toBeInTheDocument();
    const user = screen.getByRole("list", { name: "Registry (this user)" });
    expect(within(user).getAllByRole("switch")).toHaveLength(2);
    expect(within(user).getByText("Program not found")).toBeInTheDocument();

    expect(screen.getByRole("switch", { name: "Start Vendor with Windows" })).toBeDisabled();
    expect(screen.getByText("Needs administrator")).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Start \\OneDrive with Windows" })).toBeDisabled();
    expect(screen.getByText("Scheduled task: read-only")).toBeInTheDocument();
  });

  it("disables an item through the backend and shows the new state", async () => {
    setup();
    renderWithProviders(<Shell />);
    const spotify = await screen.findByRole("switch", { name: "Start Spotify with Windows" });
    expect(spotify).toHaveAttribute("aria-checked", "true");

    await userEvent.click(spotify);
    expect(calls).toEqual([{ id: "runUser:Spotify", enabled: false }]);
    expect(
      await screen.findByRole("switch", { name: "Start Spotify with Windows", checked: false }),
    ).toBeInTheDocument();
  });

  it("says nothing changed in simulation mode", async () => {
    setup(true);
    renderWithProviders(<Shell />);
    await userEvent.click(await screen.findByRole("switch", { name: "Start Gone with Windows" }));
    expect(await screen.findByText("Simulation mode: nothing was changed.")).toBeInTheDocument();
  });
});
