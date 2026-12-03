import { relaunch } from "@tauri-apps/plugin-process";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { create } from "zustand";
import { useCleanStore } from "../clean/store";

export type UpdateStatus = "idle" | "checking" | "none" | "available" | "installing" | "error";

interface UpdateState {
  status: UpdateStatus;
  /** The newer version, when one is available. */
  version: string | null;
  /** Hidden until the next check after "Later". */
  dismissed: boolean;
  update: Update | null;

  check: () => Promise<void>;
  /** Downloads, checks the signature, installs and restarts. Refused while a cleanup runs. */
  install: () => Promise<void>;
  dismiss: () => void;
}

/**
 * Auto-updater (PLAN.md step 6.4, ADR 0007). The plugin refuses any file whose signature does not
 * match the public key built into the app, so a tampered download is never installed.
 */
export const useUpdateStore = create<UpdateState>()((set, get) => ({
  status: "idle",
  version: null,
  dismissed: false,
  update: null,

  check: async () => {
    if (get().status === "checking" || get().status === "installing") return;
    set({ status: "checking", dismissed: false });
    try {
      const update = await check();
      set(
        update === null
          ? { status: "none", update: null, version: null }
          : { status: "available", update, version: update.version },
      );
    } catch {
      set({ status: "error" });
    }
  },

  install: async () => {
    const { update } = get();
    if (update === null || useCleanStore.getState().phase !== "idle") return;
    set({ status: "installing" });
    try {
      await update.downloadAndInstall();
      await relaunch();
    } catch {
      set({ status: "error" });
    }
  },

  dismiss: () => {
    set({ dismissed: true });
  },
}));
