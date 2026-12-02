import { create } from "zustand";
import {
  SCAN_DONE_EVENT,
  SCAN_PROGRESS_EVENT,
  type CatalogError,
  type CategoryResult_Serialize,
  type ScanProgress,
} from "../../lib/bindings";
import { commands, errorKind, onEvent, type ErrorKind } from "../../lib/tauri";

export type CategoryResult = CategoryResult_Serialize;
export type ScanStatus = "idle" | "scanning" | "done" | "error";

interface ScanState {
  status: ScanStatus;
  /** Results of the last finished scan, largest first. */
  results: CategoryResult[];
  /** Progress events of the running scan, by category id. */
  progress: Record<string, ScanProgress>;
  done: number;
  total: number;
  error: ErrorKind | null;
  catalogErrors: CatalogError[];
  /** Checked category ids. */
  selected: ReadonlySet<string>;
  finishedAt: number | null;

  startScan: () => Promise<void>;
  cancelScan: () => Promise<void>;
  setChecked: (ids: readonly string[], checked: boolean) => void;
}

/**
 * Categories that start checked. Categories needing admin rights start unchecked unless the
 * app is elevated, and the backend already unchecks categories whose app is running.
 */
export function defaultSelection(results: readonly CategoryResult[], elevated: boolean) {
  return new Set(
    results
      .filter((r) => r.defaultChecked && (elevated || !r.requiresAdmin) && r.bytes > 0)
      .map((r) => r.id),
  );
}

export const useScanStore = create<ScanState>()((set, get) => ({
  status: "idle",
  results: [],
  progress: {},
  done: 0,
  total: 0,
  error: null,
  catalogErrors: [],
  selected: new Set(),
  finishedAt: null,

  startScan: async () => {
    if (get().status === "scanning") return;
    set({ status: "scanning", progress: {}, done: 0, total: 0, error: null });

    const unlisten = await Promise.all([
      onEvent(SCAN_PROGRESS_EVENT, (p) => {
        set((s) => ({
          progress: { ...s.progress, [p.categoryId]: p },
          done: Math.max(s.done, p.done),
          total: p.total,
        }));
      }),
      onEvent(SCAN_DONE_EVENT, (d) => {
        set({ catalogErrors: d.catalogErrors });
      }),
    ]);

    try {
      const results = [...(await commands.scanCategories())].sort((a, b) => b.bytes - a.bytes);
      // Admin-only categories start checked only when the app already runs elevated.
      const elevated = await commands.isElevated().catch(() => false);
      set({
        status: "done",
        results,
        selected: defaultSelection(results, elevated),
        finishedAt: Date.now(),
      });
    } catch (error) {
      const kind = errorKind(error);
      // A cancelled scan goes back to where it was before.
      if (kind === "cancelled") {
        set({ status: get().results.length > 0 ? "done" : "idle" });
      } else {
        set({ status: "error", error: kind });
      }
    } finally {
      for (const stop of unlisten) stop();
    }
  },

  cancelScan: async () => {
    await commands.cancelScan();
  },

  setChecked: (ids, checked) => {
    const next = new Set(get().selected);
    for (const id of ids) {
      if (checked) next.add(id);
      else next.delete(id);
    }
    set({ selected: next });
  },
}));
