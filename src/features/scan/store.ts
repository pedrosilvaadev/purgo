import { create } from "zustand";
import {
  SCAN_DONE_EVENT,
  SCAN_PROGRESS_EVENT,
  type CatalogError,
  type CategoryResult_Serialize,
  type ScanLevel,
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

  /** Level of the next scan. Starts from the saved setting; the Smart Scan hero can change it. */
  level: ScanLevel;
  setLevel: (level: ScanLevel) => void;
  /** Scans at `level`, or at the current `level` when omitted (retry, scan again). */
  startScan: (level?: ScanLevel) => Promise<void>;
  cancelScan: () => Promise<void>;
  setChecked: (ids: readonly string[], checked: boolean) => void;
}

/**
 * Categories that start checked. Advanced categories never do, and neither do those needing
 * admin rights unless the app is elevated; the backend already unchecks categories whose app is
 * running.
 */
export function defaultSelection(results: readonly CategoryResult[], elevated: boolean) {
  return new Set(
    results
      .filter(
        (r) =>
          r.defaultChecked &&
          r.risk !== "advanced" &&
          (elevated || !r.requiresAdmin) &&
          r.bytes > 0,
      )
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

  level: "simple",
  setLevel: (level) => {
    set({ level });
  },

  startScan: async (level) => {
    if (get().status === "scanning") return;
    const scanLevel = level ?? get().level;
    set({ level: scanLevel, status: "scanning", progress: {}, done: 0, total: 0, error: null });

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
      const results = [...(await commands.scanCategories(scanLevel))].sort(
        (a, b) => b.bytes - a.bytes,
      );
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
