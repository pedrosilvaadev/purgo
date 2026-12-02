import { create } from "zustand";
import type { TreeNode_Serialize } from "../../lib/bindings";
import { commands, errorKind, type ErrorKind } from "../../lib/tauri";

export type TreeNode = TreeNode_Serialize;

/** Rings fetched per call: the root plus this many levels. */
export const TREE_DEPTH = 4;

/** Where the map starts: the user profile (`null`) or a drive root such as `C:\`. */
export type MapRoot = string | null;

interface SpaceLensState {
  status: "idle" | "loading" | "done" | "error";
  root: MapRoot;
  /** Breadcrumb: the first entry is the map root, the last is the node shown. */
  stack: TreeNode[];
  error: ErrorKind | null;

  load: (root: MapRoot) => Promise<void>;
  /** Shows a folder: from the loaded tree when its children are there, otherwise fetched. */
  open: (node: TreeNode) => Promise<void>;
  /** Goes back to the breadcrumb entry at `index`. */
  back: (index: number) => void;
  cancel: () => Promise<void>;
}

export function canOpen(node: TreeNode): boolean {
  return node.isDir && node.path !== null && (node.children.length > 0 || node.hasMore);
}

export const useSpaceLensStore = create<SpaceLensState>()((set, get) => ({
  status: "idle",
  root: null,
  stack: [],
  error: null,

  load: async (root) => {
    set({ status: "loading", root, error: null });
    try {
      const tree = await commands.buildTree(root, TREE_DEPTH);
      set({ status: "done", stack: [tree.root] });
    } catch (error) {
      const kind = errorKind(error);
      set({
        status: kind === "cancelled" ? (get().stack.length > 0 ? "done" : "idle") : "error",
        error: kind === "cancelled" ? null : kind,
      });
    }
  },

  open: async (node) => {
    if (!canOpen(node) || node.path === null) return;
    if (node.children.length > 0) {
      set({ stack: [...get().stack, node] });
      return;
    }
    const stack = get().stack;
    set({ status: "loading", error: null });
    try {
      const tree = await commands.buildTree(node.path, TREE_DEPTH);
      set({ status: "done", stack: [...stack, tree.root] });
    } catch (error) {
      const kind = errorKind(error);
      set(kind === "cancelled" ? { status: "done" } : { status: "error", error: kind });
    }
  },

  back: (index) => {
    set({ stack: get().stack.slice(0, index + 1), status: "done" });
  },

  cancel: async () => {
    await commands.cancelScan();
  },
}));
