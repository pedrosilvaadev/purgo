import { useQueryClient } from "@tanstack/react-query";
import type { TFunction } from "i18next";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { useCleanStore, type CleanPlan, type CleanReport } from "../features/clean/store";
import { useScanStore } from "../features/scan/store";
import { dataKey, useLocale } from "../i18n";
import type {
  CleanProgress_Serialize,
  PlanItemSummary_Serialize,
  PlanWarning_Serialize,
} from "../lib/bindings";
import { formatCount, formatElapsed, formatSize, ratio } from "../lib/format";
import { queryKeys } from "../lib/tauri";
import { Button } from "./Button";
import { Dialog } from "./Dialog";
import { HoldButton } from "./HoldButton";
import { CheckIcon, ShieldIcon, WarningIcon } from "./icons";
import { ProgressBar } from "./ProgressBar";
import { RiskBadge } from "./RiskBadge";
import { SizeBadge } from "./SizeBadge";

function SimulationNotice() {
  const { t } = useTranslation();
  return (
    <p className="mb-4 flex items-center gap-2 rounded-control bg-warning-soft px-3 py-2 font-medium text-warning">
      <ShieldIcon size={16} />
      {t("confirm.simulation")}
    </p>
  );
}

function itemName(t: TFunction, item: PlanItemSummary_Serialize) {
  if (item.nameKey !== null) return t(dataKey(item.nameKey));
  return item.path ?? "";
}

function warningText(t: TFunction, warning: PlanWarning_Serialize) {
  switch (warning.code) {
    case "appRunning":
      return t("warning.appRunning", { app: warning.detail ?? "" });
    default:
      return t(`warning.${warning.code}`);
  }
}

function Confirm({ plan }: { plan: CleanPlan }) {
  const { t } = useTranslation();
  const locale = useLocale();
  const permanent = plan.destination === "permanent";
  const items = [...plan.items].sort((a, b) => b.bytes - a.bytes);
  const hasAdvanced = items.some((i) => i.risk === "advanced");

  return (
    <>
      {plan.dryRun && <SimulationNotice />}
      {/* Advanced warning */}
      {hasAdvanced && (
        <p
          role="alert"
          className="mb-4 flex items-start gap-2 rounded-control bg-danger-soft px-3 py-2 font-medium text-danger"
        >
          <WarningIcon size={16} className="mt-0.5 shrink-0" />
          {t("confirm.advancedWarning")}
        </p>
      )}
      <p className="mb-3">
        {t(permanent ? "confirm.leadPermanent" : "confirm.leadRecycle", {
          size: formatSize(plan.totalBytes, locale),
        })}
      </p>
      <ul className="mb-3 divide-y divide-line rounded-control border border-line">
        {items.map((item, index) => (
          <li
            key={item.categoryId ?? item.path ?? index}
            className="flex items-center gap-3 px-3 py-2"
          >
            <span className="min-w-0 flex-1 truncate">
              {itemName(t, item)}
              {item.excludedCount > 0 && (
                <span className="text-muted">
                  {" — "}
                  {t("confirm.partial", {
                    included: item.itemCount - item.excludedCount,
                    total: item.itemCount,
                  })}
                </span>
              )}
            </span>
            {item.risk !== null && <RiskBadge risk={item.risk} />}
            <span className="text-[13px] text-muted">{t(`destination.${item.destination}`)}</span>
            <SizeBadge bytes={item.bytes} locale={locale} className="w-20" />
          </li>
        ))}
      </ul>
      <p className="flex justify-between font-semibold">
        <span>{t("confirm.total")}</span>
        <span className="font-mono tabular-nums">{formatSize(plan.totalBytes, locale)}</span>
      </p>
      <p className="mt-1 text-muted">
        {t("footer.destination")} {t(`destination.${plan.destination}`)}
      </p>
      {plan.warnings.length > 0 && (
        <ul className="mt-4 flex flex-col gap-1.5">
          {plan.warnings.map((w, i) => (
            <li key={i} className="flex items-start gap-2 text-warning">
              <WarningIcon size={16} className="mt-0.5 shrink-0" />
              <span>
                {w.categoryId !== null && <strong>{categoryLabel(t, plan, w.categoryId)}: </strong>}
                {warningText(t, w)}
              </span>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

function categoryLabel(t: TFunction, plan: CleanPlan, categoryId: string): string {
  const item = plan.items.find((i) => i.categoryId === categoryId);
  return item?.nameKey ? t(dataKey(item.nameKey)) : categoryId;
}

/** Nothing moved for this long: the bar turns indeterminate. */
const STALL_MS = 2000;

/** Current time, refreshed every `intervalMs` while mounted. */
function useNow(intervalMs: number): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const id = setInterval(() => {
      setNow(Date.now());
    }, intervalMs);
    return () => {
      clearInterval(id);
    };
  }, [intervalMs]);
  return now;
}

function stepText(t: TFunction, progress: CleanProgress_Serialize | null): string {
  if (progress === null) return t("clean.step.deletingGeneric");
  const name =
    progress.nameKey !== null ? t(dataKey(progress.nameKey)) : (progress.currentName ?? "");
  switch (progress.step) {
    case "deleting":
      return name === "" ? t("clean.step.deletingGeneric") : t("clean.step.deleting", { name });
    case "runningCommand":
      return t("clean.step.runningCommand", { name });
    default:
      return t(`clean.step.${progress.step}`);
  }
}

function Cleaning() {
  const { t } = useTranslation();
  const locale = useLocale();
  const progress = useCleanStore((s) => s.progress);
  const startedAt = useCleanStore((s) => s.startedAt);
  const changedAt = useCleanStore((s) => s.changedAt);
  const now = useNow(500);

  const measurable = progress !== null && progress.step === "deleting" && progress.bytesTotal > 0;
  const stalled = changedAt !== null && now - changedAt >= STALL_MS;
  const value = measurable && !stalled ? ratio(progress.bytesDone, progress.bytesTotal) : null;
  const elapsed = startedAt === null ? 0 : now - startedAt;

  return (
    <div className="flex flex-col gap-3">
      <p aria-live="polite" className="truncate">
        {stepText(t, progress)}
      </p>
      <ProgressBar label={t("clean.progress")} value={value} />
      <ul className="flex flex-col gap-0.5 text-[13px] text-muted">
        <li>{t("clean.running", { size: formatSize(progress?.freedBytes ?? 0, locale) })}</li>
        <li>
          {t("clean.filesRemoved", {
            count: progress?.filesDone ?? 0,
            formatted: formatCount(progress?.filesDone ?? 0, locale),
          })}
        </li>
        <li>{t("clean.elapsed", { time: formatElapsed(elapsed) })}</li>
      </ul>
    </div>
  );
}

function Result({ report }: { report: CleanReport }) {
  const { t } = useTranslation();
  const locale = useLocale();
  const results = useScanStore((s) => s.results);
  const nameOf = (id: string | null) => {
    const r = results.find((c) => c.id === id);
    return r ? t(dataKey(r.nameKey)) : (id ?? "");
  };

  return (
    <>
      {report.dryRun && <SimulationNotice />}
      <div className="mb-4 flex items-center gap-3">
        <span className="grid size-10 place-items-center rounded-full bg-accent-soft text-accent">
          <CheckIcon />
        </span>
        <p className="font-display text-2xl font-semibold" aria-live="polite">
          {t(report.dryRun ? "result.wouldFree" : "result.freed", {
            size: formatSize(report.freedBytes, locale),
          })}
        </p>
      </div>
      <ul className="mb-3 flex flex-col gap-1 text-muted">
        <li>
          {t("result.deleted", {
            count: report.deleted,
            formatted: formatCount(report.deleted, locale),
          })}
        </li>
        {report.recycledBytes > 0 && (
          <li>{t("result.recycled", { size: formatSize(report.recycledBytes, locale) })}</li>
        )}
        {report.cancelled && <li className="text-warning">{t("result.cancelled")}</li>}
      </ul>
      {report.skippedTotal > 0 && (
        <div>
          <p className="mb-2 font-semibold">
            {t("result.skipped", { count: report.skippedTotal })}
          </p>
          <ul className="max-h-48 divide-y divide-line overflow-auto rounded-control border border-line text-[13px]">
            {report.skipped.map((s, i) => (
              <li key={i} className="px-3 py-1.5">
                <span className="font-medium">{t(`skip.${s.kind}`)}</span>
                <span className="text-muted"> · {nameOf(s.categoryId)}</span>
                {s.path !== null && <p className="truncate text-muted">{s.path}</p>}
              </li>
            ))}
          </ul>
          {report.skippedTotal > report.skipped.length && (
            <p className="mt-1 text-[13px] text-muted">
              {t("result.moreSkipped", { count: report.skippedTotal - report.skipped.length })}
            </p>
          )}
        </div>
      )}
    </>
  );
}

/** Confirmation, progress and report of a cleanup, driven by the clean store. */
export function CleanDialog() {
  const { t } = useTranslation();
  const client = useQueryClient();
  const { phase, plan, report, error, confirm, cancel, close, onFinished } = useCleanStore();

  if (phase === "idle" || phase === "planning") return null;

  if (phase === "error") {
    return (
      <Dialog
        title={t("clean.failedTitle")}
        onDismiss={close}
        footer={<Button onClick={close}>{t("common.close")}</Button>}
      >
        <p>{t(`error.${error ?? "internal"}`)}</p>
      </Dialog>
    );
  }

  if (phase === "confirm" && plan !== null) {
    const permanent = plan.destination === "permanent";
    const empty = plan.items.every(
      (i) => i.bytes === 0 && i.mode !== "recycleBin" && i.mode !== "command",
    );
    return (
      <Dialog
        title={t("confirm.title")}
        onDismiss={close}
        footer={
          <>
            <Button onClick={close}>{t("common.cancel")}</Button>
            {permanent ? (
              <HoldButton
                hint={t("confirm.holdHint")}
                disabled={empty}
                onComplete={() => void confirm()}
              >
                {t(plan.dryRun ? "confirm.holdSimulate" : "confirm.holdDelete")}
              </HoldButton>
            ) : (
              <Button variant="primary" disabled={empty} onClick={() => void confirm()}>
                {t(plan.dryRun ? "confirm.simulateRecycle" : "confirm.moveToRecycle")}
              </Button>
            )}
          </>
        }
      >
        <Confirm plan={plan} />
      </Dialog>
    );
  }

  if (phase === "cleaning") {
    return (
      <Dialog
        title={t("clean.title")}
        footer={<Button onClick={() => void cancel()}>{t("common.cancel")}</Button>}
      >
        <Cleaning />
      </Dialog>
    );
  }

  if (report === null) return null;
  const finish = () => {
    close();
    void client.invalidateQueries({ queryKey: queryKeys.diskUsage });
    // The sizes changed: scan again so the lists show what is left.
    if (!report.dryRun) onFinished?.();
  };
  return (
    <Dialog
      title={t(report.dryRun ? "result.titleSimulation" : "result.title")}
      onDismiss={finish}
      footer={
        <Button variant="primary" onClick={finish}>
          {t("result.done")}
        </Button>
      }
    >
      <Result report={report} />
    </Dialog>
  );
}
