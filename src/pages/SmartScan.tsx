import { useTranslation } from "react-i18next";
import {
  Button,
  Card,
  EmptyState,
  ProgressBar,
  RiskBadge,
  SizeBadge,
  Skeleton,
} from "../components";
import { ChevronRightIcon, SparkleIcon, WarningIcon } from "../components/icons";
import { MAIN_CHANNELS } from "../features/navigation/channels";
import { useNavigation } from "../features/navigation/store";
import { CATALOG, GROUPS, levelIncludes } from "../features/scan/catalog";
import { ScanLevelPicker } from "../components/ScanLevelPicker";
import { SelectionFooter } from "../components/SelectionFooter";
import { useCleanStore } from "../features/clean/store";
import { plannedBytes, useScanStore, type CategoryResult } from "../features/scan/store";
import { dataKey, useLocale } from "../i18n";
import type { Group } from "../lib/bindings";
import { formatSize, ratio } from "../lib/format";

function Hero() {
  const { t } = useTranslation();
  const startScan = useScanStore((s) => s.startScan);
  const level = useScanStore((s) => s.level);
  const setLevel = useScanStore((s) => s.setLevel);
  return (
    <div className="flex flex-col items-center gap-4 px-6 py-16 text-center">
      <span className="relative grid size-24 place-items-center">
        <span
          aria-hidden="true"
          className="absolute inset-0 animate-ring rounded-full bg-[conic-gradient(from_0deg,var(--lw-accent),var(--lw-accent-2),transparent_70%,var(--lw-accent))] mask-[radial-gradient(circle,transparent_60%,#000_62%)] motion-reduce:animate-none"
        />
        <span
          aria-hidden="true"
          className="absolute inset-3 animate-glow-pulse rounded-full bg-accent-soft shadow-glow motion-reduce:animate-none"
        />
        <span className="glass relative grid size-16 place-items-center rounded-full border border-line text-accent">
          <SparkleIcon size={30} />
        </span>
      </span>
      <h2 className="font-display text-2xl font-semibold">{t("smartScan.heroTitle")}</h2>
      <p className="max-w-lg text-muted">{t("smartScan.heroDescription")}</p>
      <ScanLevelPicker value={level} onChange={setLevel} />
      <Button
        variant="primary"
        size="lg"
        className="mt-2 min-w-48"
        onClick={() => void startScan(level)}
      >
        {t("smartScan.analyze")}
      </Button>
    </div>
  );
}

function Scanning() {
  const { t } = useTranslation();
  const locale = useLocale();
  const { progress, done, total, cancelScan, level } = useScanStore();
  const entries = CATALOG.filter((c) => levelIncludes(level, c.risk));
  const found = Object.values(progress).reduce((sum, p) => sum + p.bytes, 0);

  return (
    <div className="mx-auto flex max-w-3xl flex-col gap-5 p-6">
      <div className="flex items-center justify-between gap-4">
        <div className="min-w-0">
          <p className="text-[15px] font-semibold">{t("smartScan.scanning")}</p>
          <p className="text-muted" aria-live="polite">
            {t("smartScan.progress", { done, total: total || entries.length })}
            {" · "}
            {t("smartScan.foundSoFar", { size: formatSize(found, locale) })}
          </p>
        </div>
        <Button onClick={() => void cancelScan()}>{t("common.cancel")}</Button>
      </div>
      <ProgressBar label={t("smartScan.scanning")} value={ratio(done, total)} />
      <ul className="grid grid-cols-2 gap-x-6 gap-y-1.5">
        {entries.map((entry) => {
          const p = progress[entry.id];
          return (
            <li key={entry.id} className="flex items-center justify-between gap-3">
              <span className={p ? "truncate" : "truncate text-muted"}>
                {t(dataKey(entry.nameKey))}
              </span>
              {p ? (
                <SizeBadge bytes={p.bytes} locale={locale} tone="muted" />
              ) : (
                <Skeleton className="h-3 w-14" />
              )}
            </li>
          );
        })}
      </ul>
    </div>
  );
}

function GroupCard({ group, results }: { group: Group; results: CategoryResult[] }) {
  const { t } = useTranslation();
  const locale = useLocale();
  const go = useNavigation((s) => s.go);
  const icon = MAIN_CHANNELS.find((c) => c.id === group)?.icon;
  const inGroup = results.filter((r) => r.group === group && r.bytes > 0);
  const bytes = inGroup.reduce((sum, r) => sum + r.bytes, 0);

  return (
    <Card className="flex flex-col">
      <div className="flex items-center gap-3">
        <span className="grid size-9 place-items-center rounded-control bg-surface-2 text-accent">
          {icon}
        </span>
        <div className="min-w-0 flex-1">
          <h3 className="font-semibold">{t(`group.${group}`)}</h3>
          <p className="text-muted">{t("smartScan.categoriesFound", { count: inGroup.length })}</p>
        </div>
        <SizeBadge bytes={bytes} locale={locale} tone="strong" className="text-lg" />
      </div>
      <ul className="mt-3 flex flex-1 flex-col gap-1 text-[13px]">
        {inGroup.slice(0, 3).map((r) => (
          <li key={r.id} className="flex items-center justify-between gap-3">
            <span className="truncate text-muted">{t(dataKey(r.nameKey))}</span>
            <RiskBadge risk={r.risk} className="ml-auto shrink-0" />
            <SizeBadge bytes={r.bytes} locale={locale} tone="muted" />
          </li>
        ))}
      </ul>
      <Button
        variant="ghost"
        size="sm"
        className="mt-3 self-start"
        icon={<ChevronRightIcon size={16} />}
        onClick={() => {
          go(group);
        }}
      >
        {t("smartScan.review", { group: t(`group.${group}`) })}
      </Button>
    </Card>
  );
}

function Results() {
  const { t } = useTranslation();
  const locale = useLocale();
  const { results, catalogErrors, startScan, selected, children, excluded } = useScanStore();
  const prepare = useCleanStore((s) => s.prepare);
  const selectionFor = useScanStore((s) => s.selectionFor);
  const cleaning = useCleanStore((s) => s.phase !== "idle");
  const total = results.reduce((sum, r) => sum + r.bytes, 0);
  const chosen = results.filter((r) => selected.has(r.id));
  const chosenBytes = chosen.reduce(
    (sum, r) => sum + plannedBytes(r, children[r.id], excluded[r.id]),
    0,
  );

  return (
    <div className="flex min-h-full flex-col">
      <div className="mx-auto flex w-full max-w-4xl flex-1 flex-col gap-5 p-6">
        <div className="flex flex-wrap items-end justify-between gap-4">
          <div>
            <p className="text-muted">{t("smartScan.recoverable")}</p>
            <p
              className="text-gradient font-mono text-5xl font-semibold tabular-nums"
              aria-live="polite"
            >
              {formatSize(total, locale)}
            </p>
          </div>
          <Button onClick={() => void startScan()}>{t("smartScan.again")}</Button>
        </div>
        {catalogErrors.length > 0 && (
          <p className="flex items-center gap-2 rounded-control bg-warning-soft px-3 py-2 text-warning">
            <WarningIcon size={16} />
            {t("smartScan.catalogErrors", { count: catalogErrors.length })}
          </p>
        )}
        <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
          {GROUPS.map((group) => (
            <GroupCard key={group} group={group} results={results} />
          ))}
        </div>
      </div>
      <SelectionFooter
        bytes={chosenBytes}
        count={chosen.length}
        destination="permanent"
        busy={cleaning}
        onClean={() => {
          void prepare(selectionFor(chosen.map((r) => r.id)), () => void startScan());
        }}
      />
    </div>
  );
}

function ScanError() {
  const { t } = useTranslation();
  const { error, startScan } = useScanStore();
  return (
    <EmptyState
      icon={<WarningIcon size={28} />}
      title={t(`error.${error ?? "internal"}`)}
      action={<Button onClick={() => void startScan()}>{t("error.retry")}</Button>}
    />
  );
}

export function SmartScan() {
  const status = useScanStore((s) => s.status);
  switch (status) {
    case "scanning":
      return <Scanning />;
    case "done":
      return <Results />;
    case "error":
      return <ScanError />;
    default:
      return <Hero />;
  }
}
