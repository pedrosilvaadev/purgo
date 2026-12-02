import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Button, Checkbox, EmptyState } from "../components";
import { CopyIcon, FolderIcon, WarningIcon } from "../components/icons";
import { SelectionFooter } from "../components/SelectionFooter";
import { useCleanStore } from "../features/clean/store";
import { canCheck, useDuplicatesStore, type DuplicateGroup } from "../features/duplicates/store";
import { useLocale } from "../i18n";
import { formatCount, formatDate, formatSize, ratio } from "../lib/format";
import { splitPath } from "./LargeFiles";

/** Groups are rendered in pages: a scan of a big Downloads folder can find thousands. */
const PAGE = 50;

function Group({ group }: { group: DuplicateGroup }) {
  const { t } = useTranslation();
  const locale = useLocale();
  const { selected, toggle } = useDuplicatesStore();
  const first = group.files[0];
  const title = first ? splitPath(first.path).name : group.hash;

  return (
    <li className="rounded-card border border-line bg-surface">
      <div className="flex items-center gap-3 border-b border-line px-4 py-2">
        <CopyIcon size={16} className="text-muted" />
        <h3 className="min-w-0 flex-1 truncate font-semibold">{title}</h3>
        <span className="text-[13px] text-muted">
          {t("duplicates.copies", {
            count: group.files.length,
            size: formatSize(group.bytes, locale),
          })}
        </span>
      </div>
      <ul>
        {group.files.map((file, index) => {
          const checked = selected.has(file.path);
          const locked = !checked && !canCheck(group, file.path, selected);
          const { name, folder } = splitPath(file.path);
          return (
            <li key={file.path} className="flex items-center gap-3 px-4 py-2 hover:bg-surface-2">
              <Checkbox
                checked={checked}
                disabled={locked}
                aria-label={file.path}
                onCheckedChange={(next) => {
                  toggle(group, file.path, next);
                }}
              />
              <div className="min-w-0 flex-1">
                <p className="truncate">
                  {name}
                  {index === 0 && (
                    <span className="ml-2 rounded-full bg-accent-soft px-2 py-0.5 text-xs text-accent">
                      {t("duplicates.oldest")}
                    </span>
                  )}
                </p>
                <p className="truncate text-[13px] text-muted">{folder}</p>
              </div>
              <span className="w-36 text-[13px] text-muted tabular-nums">
                {file.modifiedMs === null
                  ? t("largeFiles.unknown")
                  : formatDate(file.modifiedMs, locale)}
              </span>
              <button
                type="button"
                aria-label={t("list.showInExplorerFor", { name })}
                className="grid size-8 place-items-center rounded-control text-muted hover:bg-surface hover:text-text"
                onClick={() => void revealItemInDir(file.path)}
              >
                <FolderIcon size={16} />
              </button>
            </li>
          );
        })}
      </ul>
    </li>
  );
}

function Results() {
  const { t } = useTranslation();
  const locale = useLocale();
  const { groups, selected, start } = useDuplicatesStore();
  const prepare = useCleanStore((s) => s.prepare);
  const cleaning = useCleanStore((s) => s.phase !== "idle");
  const [shown, setShown] = useState(PAGE);

  if (groups.length === 0) {
    return (
      <EmptyState
        icon={<CopyIcon size={28} />}
        title={t("duplicates.emptyTitle")}
        description={t("duplicates.emptyDescription")}
      />
    );
  }

  const sizeOf = new Map(groups.flatMap((g) => g.files.map((f) => [f.path, g.bytes] as const)));
  const chosen = [...selected].filter((p) => sizeOf.has(p));
  const bytes = chosen.reduce((sum, p) => sum + (sizeOf.get(p) ?? 0), 0);
  const wasted = groups.reduce((sum, g) => sum + g.bytes * (g.files.length - 1), 0);

  return (
    <>
      <div className="min-h-0 flex-1 overflow-auto px-6 py-4">
        <p className="mb-3 text-muted">
          {t("duplicates.summary", { count: groups.length, size: formatSize(wasted, locale) })}
        </p>
        <ul className="flex flex-col gap-3" aria-label={t("nav.duplicates")}>
          {groups.slice(0, shown).map((group) => (
            <Group key={group.hash} group={group} />
          ))}
        </ul>
        {groups.length > shown && (
          <Button
            className="mt-3"
            onClick={() => {
              setShown((n) => n + PAGE);
            }}
          >
            {t("duplicates.more", { count: groups.length - shown })}
          </Button>
        )}
      </div>
      <SelectionFooter
        bytes={bytes}
        count={chosen.length}
        destination="recycleBin"
        busy={cleaning}
        onClean={() => {
          void prepare(
            { items: chosen.map((path) => ({ path, kind: "duplicate" })) },
            () => void start(),
          );
        }}
      />
    </>
  );
}

/** Channel 7: identical files (same full hash); one copy per group always stays. */
export function Duplicates() {
  const { t } = useTranslation();
  const locale = useLocale();
  const { status, error, start, progress, cancel } = useDuplicatesStore();
  const hashing = progress?.phase === "hashing";

  return (
    <div className="flex h-full flex-col">
      <div className="flex flex-wrap items-center gap-3 border-b border-line px-6 py-3">
        <Button
          variant={status === "done" ? "secondary" : "primary"}
          disabled={status === "scanning"}
          onClick={() => void start()}
        >
          {t(status === "done" ? "largeFiles.again" : "largeFiles.find")}
        </Button>
        <p className="text-[13px] text-muted">{t("duplicates.scope")}</p>
      </div>
      {status === "scanning" && (
        <div className="flex flex-col items-center gap-4 p-12 text-center" aria-busy="true">
          <p aria-live="polite">
            {hashing
              ? t("duplicates.hashing", {
                  percent: Math.round(ratio(progress.done, progress.total) * 100),
                })
              : t("duplicates.listing", { files: formatCount(progress?.done ?? 0, locale) })}
          </p>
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
          icon={<CopyIcon size={28} />}
          title={t("duplicates.idleTitle")}
          description={t("duplicates.idleDescription")}
        />
      )}
    </div>
  );
}
