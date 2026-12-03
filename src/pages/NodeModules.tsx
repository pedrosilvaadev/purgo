import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { useTranslation } from "react-i18next";
import { Button, EmptyState } from "../components";
import { InfoIcon, PackageIcon, WarningIcon } from "../components/icons";
import { ItemList, type ListItem } from "../components/ItemList";
import { SelectionFooter } from "../components/SelectionFooter";
import { useCleanStore } from "../features/clean/store";
import { AGES_DAYS, useNodeModulesStore } from "../features/nodeModules/store";
import { useLocale } from "../i18n";
import { formatDate } from "../lib/format";
import { splitPath } from "./LargeFiles";

function Toolbar() {
  const { t } = useTranslation();
  const { minAgeDays, setMinAgeDays, start, status } = useNodeModulesStore();
  return (
    <div className="flex flex-wrap items-center gap-3 border-b border-line px-6 py-3">
      <label className="flex items-center gap-2">
        <span>{t("nodeModules.age")}</span>
        <select
          className="h-9 rounded-control border border-line bg-surface px-2"
          value={minAgeDays}
          disabled={status === "scanning"}
          onChange={(e) => {
            setMinAgeDays(Number(e.target.value));
          }}
        >
          {AGES_DAYS.map((days) => (
            <option key={days} value={days}>
              {t("nodeModules.days", { count: days })}
            </option>
          ))}
        </select>
      </label>
      <Button
        variant={status === "done" ? "secondary" : "primary"}
        disabled={status === "scanning"}
        onClick={() => void start()}
      >
        {t(status === "done" ? "largeFiles.again" : "largeFiles.find")}
      </Button>
    </div>
  );
}

function Results() {
  const { t } = useTranslation();
  const locale = useLocale();
  const { folders, selected, setChecked, start } = useNodeModulesStore();
  const prepare = useCleanStore((s) => s.prepare);
  const cleaning = useCleanStore((s) => s.phase !== "idle");

  if (folders.length === 0) {
    return (
      <EmptyState
        icon={<PackageIcon size={28} />}
        title={t("nodeModules.emptyTitle")}
        description={t("nodeModules.emptyDescription")}
      />
    );
  }

  const items: ListItem[] = folders.map((folder) => ({
    id: folder.path,
    name: splitPath(folder.project).name,
    note: folder.project,
    bytes: folder.bytes,
    detail:
      folder.lastUsedMs === null ? t("largeFiles.unknown") : formatDate(folder.lastUsedMs, locale),
    sortValue: folder.lastUsedMs ?? 0,
    checked: selected.has(folder.path),
    onOpen: () => {
      void revealItemInDir(folder.path);
    },
  }));
  const chosen = folders.filter((f) => selected.has(f.path));
  const bytes = chosen.reduce((sum, f) => sum + f.bytes, 0);

  return (
    <>
      <p className="flex items-center gap-2 border-b border-line px-6 py-2 text-[13px] text-muted">
        <InfoIcon size={16} className="shrink-0" />
        {t("nodeModules.notice")}
      </p>
      <ItemList
        items={items}
        label={t("nav.nodeModules")}
        detailLabel={t("nodeModules.lastUsed")}
        onToggle={setChecked}
      />
      <SelectionFooter
        bytes={bytes}
        count={chosen.length}
        destination="permanent"
        busy={cleaning}
        onClean={() => {
          void prepare(
            { items: chosen.map((f) => ({ path: f.path, kind: "nodeModules" })) },
            () => void start(),
          );
        }}
      />
    </>
  );
}

/** Channel 6: top-level `node_modules` folders, stale ones checked, deleted permanently. */
export function NodeModules() {
  const { t } = useTranslation();
  const { status, error, start, progress, cancel } = useNodeModulesStore();
  return (
    <div className="flex h-full flex-col">
      <Toolbar />
      {status === "scanning" && (
        <div className="flex flex-col items-center gap-4 p-12 text-center" aria-busy="true">
          <p aria-live="polite">{t("nodeModules.scanning", { count: progress?.found ?? 0 })}</p>
          <Button onClick={() => void cancel()}>{t("common.cancel")}</Button>
        </div>
      )}
      {status === "done" && <Results />}
      {status === "error" && (
        <EmptyState
          icon={<WarningIcon size={28} />}
          title={t(`error.${error ?? "internal"}`)}
          action={<Button onClick={() => void start()}>{t("error.retry")}</Button>}
        />
      )}
      {status === "idle" && (
        <EmptyState
          icon={<PackageIcon size={28} />}
          title={t("nodeModules.idleTitle")}
          description={t("nodeModules.idleDescription")}
        />
      )}
    </div>
  );
}
