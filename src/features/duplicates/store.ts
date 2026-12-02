import { create } from "zustand";
import {
  DUPLICATES_PROGRESS_EVENT,
  type DuplicateGroup_Serialize,
  type DuplicatesProgress,
} from "../../lib/bindings";
import { commands, errorKind, onEvent, type ErrorKind } from "../../lib/tauri";

export type DuplicateGroup = DuplicateGroup_Serialize;

/** Every copy but the first (the oldest), the default pick of PLAN.md step 5.3. */
export function defaultDuplicateSelection(groups: readonly DuplicateGroup[]): Set<string> {
  return new Set(groups.flatMap((g) => g.files.slice(1).map((f) => f.path)));
}

/** A copy may be checked only if another copy of its group stays unchecked. */
export function canCheck(group: DuplicateGroup, path: string, selected: ReadonlySet<string>) {
  return group.files.some((f) => f.path !== path && !selected.has(f.path));
}

interface DuplicatesState {
  status: "idle" | "scanning" | "done" | "error";
  groups: DuplicateGroup[];
  progress: DuplicatesProgress | null;
  error: ErrorKind | null;
  selected: ReadonlySet<string>;

  /** Folders searched besides Downloads, Documents and Desktop (from the settings). */
  extraFolders: string[];
  setExtraFolders: (folders: string[]) => void;
  start: () => Promise<void>;
  cancel: () => Promise<void>;
  /** Checks or unchecks one copy. Refuses to check the last unchecked copy of a group. */
  toggle: (group: DuplicateGroup, path: string, checked: boolean) => void;
}

export const useDuplicatesStore = create<DuplicatesState>()((set, get) => ({
  status: "idle",
  groups: [],
  progress: null,
  error: null,
  selected: new Set(),
  extraFolders: [],

  setExtraFolders: (extraFolders) => {
    set({ extraFolders });
  },

  start: async () => {
    if (get().status === "scanning") return;
    const previous = get().status;
    set({ status: "scanning", progress: null, error: null });
    const unlisten = await onEvent(DUPLICATES_PROGRESS_EVENT, (progress) => {
      set({ progress });
    });
    try {
      const scan = await commands.findDuplicates(get().extraFolders);
      set({
        status: "done",
        groups: scan.groups,
        selected: defaultDuplicateSelection(scan.groups),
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

  toggle: (group, path, checked) => {
    const { selected } = get();
    if (checked && !canCheck(group, path, selected)) return;
    const next = new Set(selected);
    if (checked) next.add(path);
    else next.delete(path);
    set({ selected: next });
  },
}));
