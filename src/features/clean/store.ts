import { create } from "zustand";
import {
  CLEAN_PROGRESS_EVENT,
  type CleanPlan_Serialize,
  type CleanProgress_Serialize,
  type CleanReport_Serialize,
  type CleanSelection_Deserialize,
} from "../../lib/bindings";
import { commands, errorKind, onEvent, type ErrorKind } from "../../lib/tauri";

export type CleanPlan = CleanPlan_Serialize;
export type CleanReport = CleanReport_Serialize;
export type CleanPhase = "idle" | "planning" | "confirm" | "cleaning" | "result" | "error";

interface CleanState {
  phase: CleanPhase;
  plan: CleanPlan | null;
  progress: CleanProgress_Serialize | null;
  report: CleanReport | null;
  error: ErrorKind | null;
  /** When the cleanup was confirmed (ms since epoch), for the elapsed time. */
  startedAt: number | null;
  /** Last time the progress actually moved (bytes, files or step). */
  changedAt: number | null;
  /** Bytes cleaned by real (not simulated) runs since the app started. Not persisted. */
  session: { freedBytes: number; recycledBytes: number };
  /** Refreshes the screen that started the cleanup (after a real, not simulated, run). */
  onFinished: (() => void) | null;

  /** Asks the backend for a validated plan and opens the confirmation. */
  prepare: (selection: CleanSelection_Deserialize, onFinished?: () => void) => Promise<void>;
  /** Runs the confirmed plan. Only the plan id goes back to the backend. */
  confirm: () => Promise<void>;
  /** Cancels the running cleanup; items already deleted stay deleted. */
  cancel: () => Promise<void>;
  /** Closes the dialog. */
  close: () => void;
}

/**
 * The cleanup flow of PLAN.md section 3: plan → confirmation → execution → report. The UI
 * never sends paths to delete, only the selection (to build a plan) and the plan id.
 */
export const useCleanStore = create<CleanState>()((set, get) => ({
  phase: "idle",
  plan: null,
  progress: null,
  report: null,
  error: null,
  startedAt: null,
  changedAt: null,
  session: { freedBytes: 0, recycledBytes: 0 },
  onFinished: null,

  prepare: async (selection, onFinished) => {
    set({
      phase: "planning",
      plan: null,
      report: null,
      progress: null,
      error: null,
      onFinished: onFinished ?? null,
    });
    try {
      const plan = await commands.buildCleanPlan(selection);
      set({ phase: "confirm", plan });
    } catch (error) {
      set({ phase: "error", error: errorKind(error) });
    }
  },

  confirm: async () => {
    const { plan, phase } = get();
    if (plan === null || phase !== "confirm") return;
    const startedAt = Date.now();
    set({ phase: "cleaning", progress: null, startedAt, changedAt: startedAt });
    const unlisten = await onEvent(CLEAN_PROGRESS_EVENT, (progress) => {
      set((state) => {
        const prev = state.progress;
        const changed =
          prev === null ||
          prev.bytesDone !== progress.bytesDone ||
          prev.filesDone !== progress.filesDone ||
          prev.step !== progress.step;
        return { progress, changedAt: changed ? Date.now() : state.changedAt };
      });
    });
    try {
      const report = await commands.executeCleanPlan(plan.id);
      set((state) => ({
        phase: "result",
        report,
        session: report.dryRun
          ? state.session
          : {
              freedBytes: state.session.freedBytes + report.freedBytes,
              recycledBytes: state.session.recycledBytes + report.recycledBytes,
            },
      }));
    } catch (error) {
      set({ phase: "error", error: errorKind(error) });
    } finally {
      unlisten();
    }
  },

  cancel: async () => {
    await commands.cancelClean();
  },

  close: () => {
    set({
      phase: "idle",
      plan: null,
      progress: null,
      report: null,
      error: null,
      startedAt: null,
      changedAt: null,
      onFinished: null,
    });
  },
}));
