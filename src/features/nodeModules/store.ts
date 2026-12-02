import { create } from "zustand";
import {
  NODE_MODULES_PROGRESS_EVENT,
  type NodeModulesFolder_Serialize,
  type NodeModulesProgress,
} from "../../lib/bindings";
import { commands, errorKind, onEvent, type ErrorKind } from "../../lib/tauri";

export type NodeModulesFolder = NodeModulesFolder_Serialize;

/** Ages offered on the screen, in days. 30 days is the default (PLAN.md step 5.2). */
export const AGES_DAYS = [7, 30, 90, 180, 365] as const;
export const DEFAULT_AGE_DAYS = 30;

interface NodeModulesState {
  status: "idle" | "scanning" | "done" | "error";
  minAgeDays: number;
  folders: NodeModulesFolder[];
  progress: NodeModulesProgress | null;
  error: ErrorKind | null;
  /** Checked paths. Stale folders start checked: `pnpm install` brings them back. */
  selected: ReadonlySet<string>;

  setMinAgeDays: (days: number) => void;
  start: () => Promise<void>;
  cancel: () => Promise<void>;
  setChecked: (paths: readonly string[], checked: boolean) => void;
}

export const useNodeModulesStore = create<NodeModulesState>()((set, get) => ({
  status: "idle",
  minAgeDays: DEFAULT_AGE_DAYS,
  folders: [],
  progress: null,
  error: null,
  selected: new Set(),

  setMinAgeDays: (minAgeDays) => {
    set({ minAgeDays });
  },

  start: async () => {
    if (get().status === "scanning") return;
    const previous = get().status;
    set({ status: "scanning", progress: null, error: null });
    const unlisten = await onEvent(NODE_MODULES_PROGRESS_EVENT, (progress) => {
      set({ progress });
    });
    try {
      const scan = await commands.findNodeModules(get().minAgeDays);
      set({
        status: "done",
        folders: scan.folders,
        selected: new Set(scan.folders.filter((f) => f.stale).map((f) => f.path)),
      });
    } catch (error) {
      const kind = errorKind(error);
      if (kind === "cancelled") set({ status: previous === "done" ? "done" : "idle" });
      else set({ status: "error", error: kind });
    } finally {
      unlisten();
    }
  },

  cancel: async () => {
    await commands.cancelScan();
  },

  setChecked: (paths, checked) => {
    const next = new Set(get().selected);
    for (const p of paths) {
      if (checked) next.add(p);
      else next.delete(p);
    }
    set({ selected: next });
  },
}));
