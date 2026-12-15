import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { useCleanStore, type CleanReport } from "../features/clean/store";
import { useNavigation } from "../features/navigation/store";
import type { ChildrenState } from "../features/scan/store";
import { useLanguageStore } from "../i18n";
import type { CleanProgress_Serialize, PlanItemSummary_Serialize } from "../lib/bindings";
import { expectNoA11yViolations } from "../test/axe";
import { GB, renderWithProviders } from "../test/utils";
import { CategoryChildrenPanel } from "./CategoryChildrenPanel";
import { CleanDialog } from "./CleanDialog";
import { Dialog } from "./Dialog";
import { HOLD_MS, HoldButton } from "./HoldButton";
import { ItemList, type ListItem } from "./ItemList";
import { ScanLevelPicker } from "./ScanLevelPicker";
import { SelectionFooter } from "./SelectionFooter";
import { Sidebar } from "./Sidebar";
import { Tooltip } from "./Tooltip";

beforeEach(() => {
  useLanguageStore.getState().setPreference("en");
  useNavigation.setState({ channel: "smartScan" });
  useCleanStore.getState().close();
});

const MB = 1024 * 1024;

const ready: ChildrenState = {
  status: "ready",
  data: {
    entries: [
      {
        path: "C:\\cache\\a",
        name: "a",
        isDir: true,
        bytes: 5 * MB,
        files: 3,
        modifiedMs: Date.UTC(2026, 0, 1),
      },
      { path: "C:\\cache\\b", name: "b", isDir: false, bytes: MB, files: 1, modifiedMs: null },
    ],
    othersCount: 4,
    othersBytes: MB,
  },
};

function rows(): ListItem[] {
  return [
    {
      id: "npm",
      name: "npm cache",
      note: "Rebuilt by npm",
      bytes: 3 * GB,
      detail: "Jan 5",
      sortValue: 2,
      checked: true,
      expand: { expanded: true, label: "Hide contents of npm cache", onToggle: () => undefined },
      panel: {
        height: 200,
        node: (
          <CategoryChildrenPanel
            name="npm cache"
            state={ready}
            categoryChecked
            excluded={undefined}
            onToggle={() => undefined}
            onRetry={() => undefined}
          />
        ),
      },
      badges: <span>Admin</span>,
      onOpen: () => undefined,
    },
    {
      id: "chrome",
      name: "Chrome",
      bytes: GB,
      detail: "Jan 1",
      sortValue: 1,
      checked: false,
      indeterminate: false,
      disabled: true,
      expand: { expanded: false, label: "Show contents of Chrome", onToggle: () => undefined },
    },
  ];
}

describe("axe: components", { timeout: 15_000 }, () => {
  it("Dialog with a footer", async () => {
    render(
      <Dialog title="Title" onDismiss={() => undefined} footer={<button type="button">OK</button>}>
        <p>Body</p>
      </Dialog>,
    );
    await expectNoA11yViolations();
  });

  it("HoldButton, idle and held", async () => {
    // Real timers: axe schedules its own work with them. The hold (1.5 s) is not completed here.
    render(
      <HoldButton hint="Hold for 1.5 s" onComplete={() => undefined}>
        Delete
      </HoldButton>,
    );
    await expectNoA11yViolations();
    screen.getByRole("button", { name: "Delete" }).focus();
    fireKey("keydown", " ");
    await expectNoA11yViolations();
  });

  it("ItemList with expanded panel, disabled row, detail column and open buttons", async () => {
    render(
      <ItemList items={rows()} label="Categories" detailLabel="Last use" onToggle={() => {}} />,
    );
    await expectNoA11yViolations();
  });

  it("Sidebar", async () => {
    render(<Sidebar />);
    await expectNoA11yViolations();
  });

  it("Tooltip, open", async () => {
    render(
      <Tooltip label="Full name">
        <button type="button">Trigger</button>
      </Tooltip>,
    );
    await userEvent.tab();
    expect(screen.getByRole("tooltip")).toBeInTheDocument();
    await expectNoA11yViolations();
  });

  it("CategoryChildrenPanel: loading, error, ready, empty", async () => {
    const states: (ChildrenState | undefined)[] = [
      undefined,
      { status: "loading" },
      { status: "error", error: "internal" },
      ready,
      { status: "ready", data: { entries: [], othersCount: 0, othersBytes: 0 } },
    ];
    for (const state of states) {
      const { unmount } = render(
        <CategoryChildrenPanel
          name="npm cache"
          state={state}
          categoryChecked={false}
          excluded={undefined}
          onToggle={() => undefined}
          onRetry={() => undefined}
        />,
      );
      await expectNoA11yViolations();
      unmount();
    }
  });

  it("SelectionFooter, enabled and disabled", async () => {
    for (const count of [0, 2]) {
      const { unmount } = render(
        <SelectionFooter bytes={GB} count={count} destination="permanent" onClean={() => {}} />,
      );
      await expectNoA11yViolations();
      unmount();
    }
  });

  it("ScanLevelPicker", async () => {
    render(<ScanLevelPicker value="medium" onChange={() => undefined} />);
    await expectNoA11yViolations();
  });
});

const item = (over: Partial<PlanItemSummary_Serialize> = {}): PlanItemSummary_Serialize => ({
  categoryId: "npm",
  nameKey: "category.npm.name",
  path: null,
  mode: "contents",
  risk: "advanced",
  bytes: GB,
  files: 3,
  destination: "permanent",
  denied: 0,
  excludedCount: 1,
  itemCount: 3,
  ...over,
});

const progress: CleanProgress_Serialize = {
  categoryId: "npm",
  nameKey: "category.npm.name",
  currentName: null,
  step: "deleting",
  done: 1,
  total: 3,
  freedBytes: GB,
  bytesDone: 500,
  bytesTotal: 1000,
  filesDone: 12,
};

const report: CleanReport = {
  planId: "p1",
  freedBytes: GB,
  recycledBytes: GB,
  freeSpaceDelta: GB,
  deleted: 1200,
  skipped: [{ categoryId: "npm", path: "C:\\x", kind: "locked", message: "m" }],
  skippedTotal: 3,
  dryRun: true,
  cancelled: true,
  categories: ["npm"],
  destination: "permanent",
};

function plan(destination: "permanent" | "recycleBin", dryRun = false) {
  return {
    id: "p1",
    items: [item({ destination }), item({ categoryId: null, nameKey: null, path: "C:\\f.iso" })],
    totalBytes: 2 * GB,
    destination,
    warnings: [{ code: "appRunning" as const, categoryId: "npm", detail: "node" }],
    dryRun,
    expiresInSecs: 300,
  };
}

describe("axe: CleanDialog phases", { timeout: 15_000 }, () => {
  it.each([
    [
      "confirm (permanent, simulation)",
      { phase: "confirm" as const, plan: plan("permanent", true) },
    ],
    ["confirm (Recycle Bin)", { phase: "confirm" as const, plan: plan("recycleBin") }],
    ["cleaning", { phase: "cleaning" as const, progress, startedAt: 0, changedAt: Date.now() }],
    ["result", { phase: "result" as const, report }],
    ["error", { phase: "error" as const, error: "internal" as const }],
  ])("%s", async (_name, state) => {
    useCleanStore.setState(state);
    renderWithProviders(<CleanDialog />);
    await screen.findByRole("dialog");
    await expectNoA11yViolations();
  });

  it("is in Portuguese too", async () => {
    useLanguageStore.getState().setPreference("pt-BR");
    useCleanStore.setState({ phase: "confirm", plan: plan("permanent") });
    renderWithProviders(<CleanDialog />);
    await screen.findByRole("dialog");
    await expectNoA11yViolations();
  });
});

function fireKey(type: "keydown" | "keyup", key: string) {
  act(() => {
    (document.activeElement ?? document.body).dispatchEvent(
      new KeyboardEvent(type, { key, bubbles: true, cancelable: true }),
    );
  });
}

describe("keyboard: sidebar and shortcuts", () => {
  it("every channel is a button reachable with Tab and activated with Enter or Space", async () => {
    render(<Sidebar />);
    const nav = screen.getByRole("navigation", { name: "Channels" });
    const buttons = within(nav).getAllByRole("button");
    await userEvent.tab();
    expect(buttons[0]).toHaveFocus();
    await userEvent.tab();
    await userEvent.keyboard("{Enter}");
    expect(useNavigation.getState().channel).toBe("system");
    await userEvent.tab();
    await userEvent.keyboard(" ");
    expect(useNavigation.getState().channel).toBe("dev");
    expect(buttons[2]).toHaveAttribute("aria-current", "page");
  });

  it("announces each shortcut", () => {
    render(<Sidebar />);
    const keys = screen
      .getAllByRole("button")
      .map((b) => b.getAttribute("aria-keyshortcuts"))
      .filter((k) => k !== null);
    expect(keys).toEqual(Array.from({ length: 10 }, (_, i) => `Control+${String(i)}`));
  });
});

describe("keyboard: lists", () => {
  function Harness() {
    const [checked, setChecked] = useState(false);
    const [expanded, setExpanded] = useState(false);
    const items: ListItem[] = [
      {
        id: "a",
        name: "Alpha",
        bytes: 2,
        checked,
        expand: {
          expanded,
          label: "Show contents of Alpha",
          onToggle: () => {
            setExpanded((e) => !e);
          },
        },
        onOpen: () => undefined,
      },
      { id: "b", name: "Beta", bytes: 1, checked: false },
    ];
    return (
      <ItemList
        items={items}
        label="Files"
        onToggle={(ids, value) => {
          if (ids.includes("a")) setChecked(value);
        }}
      />
    );
  }

  it("checks rows with Space, expands with Enter and sorts from the header", async () => {
    render(<Harness />);
    await userEvent.tab();
    expect(screen.getByRole("checkbox", { name: "Select all" })).toHaveFocus();
    await userEvent.tab();
    const nameSort = screen.getByRole("button", { name: "Sort by Name" });
    expect(nameSort).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    expect(screen.getByRole("button", { name: "Name, sorted ascending" })).toHaveFocus();

    await userEvent.tab({ shift: true });
    await userEvent.tab();
    await userEvent.tab();
    await userEvent.tab();
    const expand = screen.getByRole("button", { name: "Show contents of Alpha" });
    expect(expand).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    expect(expand).toHaveAttribute("aria-expanded", "true");

    await userEvent.tab();
    const alpha = screen.getByRole("checkbox", { name: "Alpha" });
    expect(alpha).toHaveFocus();
    await userEvent.keyboard(" ");
    expect(alpha).toBeChecked();

    // The Explorer button is reachable too (the double click has a keyboard twin).
    await userEvent.tab();
    expect(screen.getByRole("button", { name: "Show Alpha in Explorer" })).toHaveFocus();
  });
});

describe("keyboard: dialog", () => {
  function Host({ onDismiss }: { onDismiss: () => void }) {
    const [open, setOpen] = useState(false);
    return (
      <>
        <button
          type="button"
          onClick={() => {
            setOpen(true);
          }}
        >
          Open
        </button>
        {open && (
          <Dialog
            title="Confirm"
            onDismiss={() => {
              setOpen(false);
              onDismiss();
            }}
            footer={
              <>
                <button type="button">First</button>
                <button type="button">Last</button>
              </>
            }
          >
            <p>Body</p>
          </Dialog>
        )}
      </>
    );
  }

  it("moves focus in, traps Tab both ways, closes on Esc and returns focus to the trigger", async () => {
    const onDismiss = vi.fn();
    render(<Host onDismiss={onDismiss} />);
    const trigger = screen.getByRole("button", { name: "Open" });
    await userEvent.click(trigger);
    const first = screen.getByRole("button", { name: "First" });
    const last = screen.getByRole("button", { name: "Last" });
    expect(first).toHaveFocus();

    await userEvent.tab();
    expect(last).toHaveFocus();
    await userEvent.tab();
    expect(first).toHaveFocus();
    await userEvent.tab({ shift: true });
    expect(last).toHaveFocus();

    await userEvent.keyboard("{Escape}");
    expect(onDismiss).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(trigger).toHaveFocus();
  });

  it("takes focus back when the focused button disappears (phase change)", async () => {
    function Phases() {
      const [phase, setPhase] = useState(1);
      return (
        <Dialog
          title="Phase"
          footer={
            phase === 1 ? (
              <button
                type="button"
                onClick={() => {
                  setPhase(2);
                }}
              >
                Next
              </button>
            ) : (
              <button type="button">Finish</button>
            )
          }
        >
          <p>Body</p>
        </Dialog>
      );
    }
    render(
      <>
        <button type="button">Behind</button>
        <Phases />
      </>,
    );
    await userEvent.keyboard("{Enter}");
    expect(screen.getByRole("button", { name: "Finish" })).toHaveFocus();
    await userEvent.tab();
    expect(screen.getByRole("button", { name: "Finish" })).toHaveFocus();
  });

  it("Tab from outside the dialog goes to its first control", async () => {
    render(
      <>
        <button type="button">Behind</button>
        <Dialog title="Only" footer={<button type="button">Close</button>}>
          <p>Body</p>
        </Dialog>
      </>,
    );
    screen.getByRole("button", { name: "Behind" }).focus();
    await userEvent.tab();
    expect(screen.getByRole("button", { name: "Close" })).toHaveFocus();
  });

  it("the cleanup confirmation puts focus on Cancel, never on the destructive button", async () => {
    useCleanStore.setState({ phase: "confirm", plan: plan("permanent") });
    renderWithProviders(<CleanDialog />);
    expect(await screen.findByRole("button", { name: "Cancel" })).toHaveFocus();
  });
});

describe("keyboard: HoldButton inside a dialog", () => {
  it("holding Space completes, and Esc cancels the hold without closing the dialog", () => {
    vi.useFakeTimers();
    try {
      const onComplete = vi.fn();
      const onDismiss = vi.fn();
      render(
        <Dialog
          title="Sure?"
          onDismiss={onDismiss}
          footer={
            <HoldButton hint="Hold" onComplete={onComplete}>
              Delete
            </HoldButton>
          }
        >
          <p>Body</p>
        </Dialog>,
      );
      expect(screen.getByRole("button", { name: "Delete" })).toHaveFocus();

      fireKey("keydown", " ");
      act(() => {
        vi.advanceTimersByTime(HOLD_MS / 2);
      });
      fireKey("keydown", "Escape");
      expect(onDismiss).not.toHaveBeenCalled();
      act(() => {
        vi.advanceTimersByTime(HOLD_MS);
      });
      expect(onComplete).not.toHaveBeenCalled();

      fireKey("keydown", "Enter");
      act(() => {
        vi.advanceTimersByTime(HOLD_MS);
      });
      expect(onComplete).toHaveBeenCalledTimes(1);

      fireKey("keydown", "Escape");
      expect(onDismiss).toHaveBeenCalledTimes(1);
    } finally {
      vi.useRealTimers();
    }
  });

  it("the hold fill keeps animating under prefers-reduced-motion (it carries information)", () => {
    render(
      <HoldButton hint="Hold" onComplete={() => undefined}>
        Delete
      </HoldButton>,
    );
    expect(screen.getByTestId("hold-progress")).toHaveAttribute("data-essential-motion");
  });
});

describe("keyboard: tooltip", () => {
  it("opens on focus, closes on blur and on Esc", async () => {
    render(
      <Tooltip label="Full name">
        <button type="button">Trigger</button>
      </Tooltip>,
    );
    await userEvent.tab();
    const trigger = screen.getByRole("button", { name: "Trigger" });
    expect(trigger).toHaveAccessibleDescription("Full name");
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("tooltip")).not.toBeInTheDocument();
    await userEvent.tab();
    expect(screen.queryByRole("tooltip")).not.toBeInTheDocument();
  });
});
