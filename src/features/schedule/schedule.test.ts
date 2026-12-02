import { beforeEach, describe, expect, it } from "vitest";
import i18n from "../../i18n";
import type { CleanReport_Serialize } from "../../lib/bindings";
import { category } from "../../test/fixtures";
import { GB, mockBackend } from "../../test/utils";
import { NOTIFY_MIN_BYTES, notificationFor } from "./Background";
import { autoSafeIds, isDue, PERIOD_MS, runScheduledScan } from "./schedule";

const DAY = 24 * 60 * 60 * 1000;

describe("schedule timing", () => {
  it("is never due while off or before the clock starts", () => {
    expect(isDue("off", 0, 10 * PERIOD_MS.monthly)).toBe(false);
    expect(isDue("weekly", null, Date.now())).toBe(false);
  });

  it("is due once a full period has passed", () => {
    const start = Date.UTC(2026, 0, 1);
    expect(isDue("weekly", start, start + 6 * DAY)).toBe(false);
    expect(isDue("weekly", start, start + 7 * DAY)).toBe(true);
    expect(isDue("monthly", start, start + 29 * DAY)).toBe(false);
    expect(isDue("monthly", start, start + 30 * DAY)).toBe(true);
  });
});

const results = [
  category({ id: "npm", bytes: 2 * GB, autoSafe: true }),
  category({ id: "user-temp", bytes: GB, autoSafe: false }),
  category({ id: "chrome", bytes: GB, autoSafe: true, blockedByProcess: "chrome.exe" }),
  category({ id: "windows-temp", bytes: GB, autoSafe: true, requiresAdmin: true }),
  category({ id: "nuget", bytes: 0, autoSafe: true }),
];

describe("auto clean selection", () => {
  it("keeps only auto-safe categories that can run now", () => {
    expect(autoSafeIds(results, false)).toEqual(["npm"]);
    expect(autoSafeIds(results, true)).toEqual(["npm", "windows-temp"]);
  });
});

describe("scheduled run", () => {
  let calls: { cmd: string; args: Record<string, unknown> }[] = [];

  beforeEach(() => {
    calls = [];
    const record =
      (cmd: string, result: unknown) =>
      (args: Record<string, unknown>): unknown => {
        calls.push({ cmd, args });
        return result;
      };
    mockBackend({
      scan_categories: record("scan_categories", results),
      is_elevated: record("is_elevated", false),
      build_clean_plan: record("build_clean_plan", { id: "plan-1" }),
      execute_clean_plan: record("execute_clean_plan", { freedBytes: 2 * GB, dryRun: false }),
    });
  });

  it("only scans and reports when auto clean is off", async () => {
    const outcome = await runScheduledScan(false);
    expect(outcome).toEqual({ kind: "found", bytes: 5 * GB });
    expect(calls.map((c) => c.cmd)).toEqual(["scan_categories"]);
  });

  it("cleans only the auto-safe categories through a normal plan", async () => {
    const outcome = await runScheduledScan(true);
    expect(outcome.kind).toBe("cleaned");
    expect(calls.find((c) => c.cmd === "build_clean_plan")?.args).toEqual({
      selection: { categories: ["npm"] },
    });
    expect(calls.find((c) => c.cmd === "execute_clean_plan")?.args).toEqual({ planId: "plan-1" });
  });
});

describe("notifications", () => {
  const t = i18n.getFixedT("en");

  it("stays quiet for small amounts and announces large ones", () => {
    expect(notificationFor({ kind: "found", bytes: NOTIFY_MIN_BYTES - 1 }, t, "en")).toBeNull();
    expect(notificationFor({ kind: "found", bytes: 12 * GB }, t, "en")?.title).toBe(
      "You can free 12 GB",
    );
  });

  it("says when an auto clean was only simulated", () => {
    const report = { freedBytes: 3 * GB, dryRun: true } as CleanReport_Serialize;
    expect(notificationFor({ kind: "cleaned", bytes: 3 * GB, report }, t, "en")?.title).toBe(
      "Auto clean (simulation): 3 GB",
    );
  });
});
