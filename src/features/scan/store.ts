import { create } from "zustand";
import {
  SCAN_DONE_EVENT,
  SCAN_PROGRESS_EVENT,
  type CatalogError,
  type CategoryChildren_Serialize,
  type CategoryResult_Serialize,
  type CleanSelection_Deserialize,
  type ScanLevel,
  type ScanProgress,
} from "../../lib/bindings";
import { commands, errorKind, onEvent, type ErrorKind } from "../../lib/tauri";

export type CategoryResult = CategoryResult_Serialize;
export type ScanStatus = "idle" | "scanning" | "done" | "error";

/** Children of one Contents-mode category, loaded when its row is expanded. */
export type ChildrenState =
  | { status: "loading" }
  | { status: "ready"; data: CategoryChildren_Serialize }
  | { status: "error"; error: ErrorKind };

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
  /** Expanded category rows. */
  expanded: ReadonlySet<string>;
  /** Listed children of expanded categories, by category id. */
  children: Readonly<Record<string, ChildrenState>>;
  /** Paths unchecked inside a category, by category id. Sent with the plan; never widen it. */
  excluded: Readonly<Record<string, ReadonlySet<string>>>;

  /** Level of the next scan. Starts from the saved setting; the Smart Scan hero can change it. */
  level: ScanLevel;
  setLevel: (level: ScanLevel) => void;
  /** Scans at `level`, or at the current `level` when omitted (retry, scan again). */
  startScan: (level?: ScanLevel) => Promise<void>;
  cancelScan: () => Promise<void>;
  setChecked: (ids: readonly string[], checked: boolean) => void;
  /** Expands or collapses a category; the first expansion lists its children. */
  toggleExpanded: (id: string) => void;
  /** Lists the children again after a failure. */
  loadChildren: (id: string) => Promise<void>;
  /** Includes or leaves out one child of a category. */
  setChildChecked: (categoryId: string, path: string, checked: boolean) => void;
  /** Selection for the plan: the categories plus the children left out of them. */
  selectionFor: (ids: readonly string[]) => CleanSelection_Deserialize;
}

/** What the plan will clean in a category: its size minus the children left out (never below 0). */
export function plannedBytes(
  category: CategoryResult,
  children: ChildrenState | undefined,
  excluded: ReadonlySet<string> | undefined,
): number {
  return Math.max(0, category.bytes - excludedBytes(children, excluded));
}

/** Bytes of the children left out of a category, once its children are loaded. */
export function excludedBytes(
  children: ChildrenState | undefined,
  excluded: ReadonlySet<string> | undefined,
): number {
  if (children?.status !== "ready" || excluded === undefined) return 0;
  return children.data.entries.filter((e) => excluded.has(e.path)).reduce((n, e) => n + e.bytes, 0);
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
  expanded: new Set(),
  children: {},
  excluded: {},

  level: "simple",
  setLevel: (level) => {
    set({ level });
  },

  startScan: async (level) => {
    if (get().status === "scanning") return;
    const scanLevel = level ?? get().level;
    set({
      level: scanLevel,
      status: "scanning",
      progress: {},
      done: 0,
      total: 0,
      error: null,
      expanded: new Set(),
      children: {},
      excluded: {},
    });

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
    // Unchecking a category forgets which of its children were left out.
    const excluded = { ...get().excluded };
    if (!checked) for (const id of ids) Reflect.deleteProperty(excluded, id);
    set({ selected: next, excluded });
  },

  toggleExpanded: (id) => {
    const expanded = new Set(get().expanded);
    if (expanded.has(id)) {
      expanded.delete(id);
      set({ expanded });
      return;
    }
    expanded.add(id);
    set({ expanded });
    if (get().children[id] === undefined) void get().loadChildren(id);
  },

  loadChildren: async (id) => {
    const loading: ChildrenState = { status: "loading" };
    set((s) => ({ children: { ...s.children, [id]: loading } }));
    let next: ChildrenState;
    try {
      next = { status: "ready", data: await commands.listCategoryChildren(id) };
    } catch (error) {
      next = { status: "error", error: errorKind(error) };
    }
    // A new scan (or a retry) replaced this request: drop the stale answer.
    if (get().children[id] !== loading) return;
    set((s) => ({ children: { ...s.children, [id]: next } }));
  },

  setChildChecked: (categoryId, path, checked) => {
    const current = new Set(get().excluded[categoryId]);
    if (checked) current.delete(path);
    else current.add(path);
    const excluded = { ...get().excluded, [categoryId]: current };
    if (current.size === 0) Reflect.deleteProperty(excluded, categoryId);
    set({ excluded });
    // Every child left out (and nothing hidden under "others"): the category is unchecked.
    const listed = get().children[categoryId];
    if (
      listed?.status === "ready" &&
      listed.data.othersCount === 0 &&
      listed.data.entries.length > 0 &&
      listed.data.entries.every((e) => current.has(e.path))
    ) {
      get().setChecked([categoryId], false);
    }
  },

  selectionFor: (ids) => {
    const { excluded } = get();
    const excludedPaths = ids.flatMap((categoryId) =>
      [...(excluded[categoryId] ?? [])].map((path) => ({ categoryId, path })),
    );
    return excludedPaths.length === 0
      ? { categories: [...ids] }
      : { categories: [...ids], excludedPaths };
  },
}));
