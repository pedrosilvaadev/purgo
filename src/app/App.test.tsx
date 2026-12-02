import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { useNavigation } from "../features/navigation/store";
import { useLanguageStore } from "../i18n";
import { GB, mockBackend, renderWithProviders } from "../test/utils";
import { Shell } from "./App";

let dryRun = { enabled: false, forcedByCli: false };

beforeEach(() => {
  useNavigation.setState({ channel: "smartScan" });
  useLanguageStore.getState().setPreference("en");
  dryRun = { enabled: false, forcedByCli: false };
  mockBackend({
    get_disk_usage: () => ({ drive: "C:", totalBytes: 500 * GB, freeBytes: 125 * GB }),
    get_dry_run: () => dryRun,
    set_dry_run: ({ enabled }) => {
      dryRun = { ...dryRun, enabled: Boolean(enabled) || dryRun.forcedByCli };
      return dryRun;
    },
    scan_categories: () => [],
  });
});

describe("layout and navigation", () => {
  it("lists the numbered channels plus Recycle Bin and Settings", () => {
    renderWithProviders(<Shell />);
    const nav = screen.getByRole("navigation", { name: "Channels" });
    const items = within(nav).getAllByRole("button");
    expect(items).toHaveLength(12);
    expect(within(nav).getByRole("button", { name: /Smart Scan/ })).toHaveAttribute(
      "aria-current",
      "page",
    );
  });

  it("switches channel on click and with Ctrl+number", async () => {
    renderWithProviders(<Shell />);
    await userEvent.click(screen.getByRole("button", { name: /Development/ }));
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Development");

    await userEvent.keyboard("{Control>}5{/Control}");
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Large files");
    expect(screen.getByRole("button", { name: /Large files/ })).toHaveAttribute(
      "aria-current",
      "page",
    );
  });

  it("shows free and total space of the system drive", async () => {
    renderWithProviders(<Shell />);
    expect(await screen.findByText("Drive C: 125 GB free of 500 GB")).toBeInTheDocument();
    expect(screen.getByRole("meter", { name: "Drive C: usage" })).toHaveAttribute(
      "aria-valuenow",
      "75",
    );
  });
});

describe("settings", () => {
  it("turns simulation mode on and shows the badge", async () => {
    useNavigation.setState({ channel: "settings" });
    renderWithProviders(<Shell />);
    const toggle = await screen.findByRole("checkbox", { name: "Simulation mode" });
    await waitFor(() => {
      expect(toggle).toBeEnabled();
    });
    expect(screen.queryByText("Simulation mode", { selector: "header span" })).toBeNull();

    await userEvent.click(toggle);
    await waitFor(() => {
      expect(toggle).toBeChecked();
    });
    expect(screen.getByText("Simulation mode", { selector: "header span" })).toBeInTheDocument();
  });

  it("keeps simulation locked on when started with --dry-run", async () => {
    dryRun = { enabled: true, forcedByCli: true };
    useNavigation.setState({ channel: "settings" });
    renderWithProviders(<Shell />);
    expect(await screen.findByText(/--dry-run/)).toBeInTheDocument();
    const toggle = screen.getByRole("checkbox", { name: "Simulation mode" });
    expect(toggle).toBeChecked();
    expect(toggle).toBeDisabled();
  });

  it("switches the language", async () => {
    useNavigation.setState({ channel: "settings" });
    renderWithProviders(<Shell />);
    await userEvent.selectOptions(screen.getByLabelText("Language"), "pt-BR");
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Configurações");
  });
});
