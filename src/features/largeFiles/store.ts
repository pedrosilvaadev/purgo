import { create } from "zustand";
import {
  LARGE_FILES_PROGRESS_EVENT,
  type LargeFile_Serialize,
  type LargeFilesProgress,
} from "../../lib/bindings";
import { commands, errorKind, onEvent, type ErrorKind } from "../../lib/tauri";

export type LargeFile = LargeFile_Serialize;

/** Minimum sizes offered on the screen, in MB. 300 MB is the default (PLAN.md step 5.1). */
export const MIN_SIZES_MB = [100, 300, 500, 1024, 5120] as const;
export const DEFAULT_MIN_MB = 300;

interface LargeFilesState {
  status: "idle" | "scanning" | "done" | "error";
  minMb: number;
  files: LargeFile[];
  /** Files at or above the minimum, including those beyond the returned list. */
  matched: number;
  scannedFiles: number;
  progress: LargeFilesProgress | null;
  error: ErrorKind | null;
  /** Checked paths. Nothing is checked by default: these are the user's own files. */
  selected: ReadonlySet<string>;

  setMinMb: (minMb: number) => void;
  start: () => Promise<void>;
  cancel: () => Promise<void>;
  setChecked: (paths: readonly string[], checked: boolean) => void;
}

export const useLargeFilesStore = create<LargeFilesState>()((set, get) => ({
  status: "idle",
  minMb: DEFAULT_MIN_MB,
  files: [],
  matched: 0,
  scannedFiles: 0,
  progress: null,
  error: null,
  selected: new Set(),

  setMinMb: (minMb) => {
    set({ minMb });
  },

  start: async () => {
    if (get().status === "scanning") return;
    const previous = get().status;
    set({ status: "scanning", progress: null, error: null });
    const unlisten = await onEvent(LARGE_FILES_PROGRESS_EVENT, (progress) => {
      set({ progress });
    });
    try {
      const scan = await commands.findLargeFiles(get().minMb);
      set({
        status: "done",
        files: scan.files,
        matched: scan.matched,
        scannedFiles: scan.scannedFiles,
        selected: new Set(),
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
