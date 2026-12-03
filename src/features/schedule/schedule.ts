import { create } from "zustand";
import { persist } from "zustand/middleware";
import type { CleanReport_Serialize, ScanSchedule } from "../../lib/bindings";
import { commands } from "../../lib/tauri";
import type { CategoryResult } from "../scan/store";

const DAY_MS = 24 * 60 * 60 * 1000;

/** Time between two scheduled scans. */
export const PERIOD_MS: Record<Exclude<ScanSchedule, "off">, number> = {
  weekly: 7 * DAY_MS,
  monthly: 30 * DAY_MS,
};

/** How often the app checks whether a scheduled scan is due. */
export const CHECK_EVERY_MS = 60 * 60 * 1000;

/**
 * Whether a scheduled scan should run now. With no previous run nothing is due: turning the
 * schedule on starts the clock instead of scanning at once.
 */
export function isDue(schedule: ScanSchedule, lastRunMs: number | null, nowMs: number): boolean {
  if (schedule === "off" || lastRunMs === null) return false;
  return nowMs - lastRunMs >= PERIOD_MS[schedule];
}

/** What a cleanup of the scanned categories would free (categories with something to delete). */
export function freeableBytes(results: readonly CategoryResult[]): number {
  return results.reduce((sum, r) => sum + r.bytes, 0);
}

/**
 * Categories auto clean may touch: marked `autoSafe` in the catalog (caches apps rebuild), with
 * something to delete, no owning app running, and no admin rights needed unless the app has them.
 */
export function autoSafeIds(results: readonly CategoryResult[], elevated: boolean): string[] {
  return results
    .filter(
      (r) =>
        r.autoSafe && r.bytes > 0 && r.blockedByProcess === null && (elevated || !r.requiresAdmin),
    )
    .map((r) => r.id);
}

interface ScheduleState {
  /** When the last scheduled scan finished (or when the schedule was turned on). */
  lastRunMs: number | null;
  setLastRun: (ms: number | null) => void;
}

/** Kept in localStorage: it is bookkeeping, not a setting. */
export const useScheduleStore = create<ScheduleState>()(
  persist(
    (set) => ({
      lastRunMs: null,
      setLastRun: (lastRunMs) => {
        set({ lastRunMs });
      },
    }),
    { name: "purgo.schedule" },
  ),
);

export type ScheduledOutcome =
  | { kind: "found"; bytes: number }
  | { kind: "cleaned"; bytes: number; report: CleanReport_Serialize };

/**
 * One scheduled run: scans the safe categories (level simple) and, when auto clean is on, cleans the auto-safe ones
 * through the usual plan (so simulation mode, the safety checks and the history all apply).
 * Throws when the scan or cleanup cannot run, for example while the user runs one.
 */
export async function runScheduledScan(autoClean: boolean): Promise<ScheduledOutcome> {
  const results = await commands.scanCategories("simple");
  const bytes = freeableBytes(results);
  if (!autoClean) return { kind: "found", bytes };

  const elevated = await commands.isElevated().catch(() => false);
  const ids = autoSafeIds(results, elevated);
  if (ids.length === 0) return { kind: "found", bytes };
  const plan = await commands.buildCleanPlan({ categories: ids });
  const report = await commands.executeCleanPlan(plan.id);
  return { kind: "cleaned", bytes, report };
}
