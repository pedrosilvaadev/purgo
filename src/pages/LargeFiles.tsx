import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { useTranslation } from "react-i18next";
import { Button, EmptyState } from "../components";
import { FileIcon, WarningIcon } from "../components/icons";
import { ItemList, type ListItem } from "../components/ItemList";
import { SelectionFooter } from "../components/SelectionFooter";
import { useCleanStore } from "../features/clean/store";
import { MIN_SIZES_MB, useLargeFilesStore, type LargeFile } from "../features/largeFiles/store";
import { useLocale } from "../i18n";
import { formatCount, formatDate, formatSize } from "../lib/format";

const MB = 1024 * 1024;

/** Splits `C:\a\b\file.iso` into the file name and its folder. */
export function splitPath(path: string): { name: string; folder: string } {
  const cut = Math.max(path.lastIndexOf("\\"), path.lastIndexOf("/"));
  return cut < 0
    ? { name: path, folder: "" }
    : { name: path.slice(cut + 1), folder: path.slice(0, cut) };
}

function Toolbar() {
  const { t } = useTranslation();
  const locale = useLocale();
  const { minMb, setMinMb, start, status } = useLargeFilesStore();
  return (
    <div className="flex flex-wrap items-center gap-3 border-b border-line px-6 py-3">
      <label className="flex items-center gap-2">
        <span>{t("largeFiles.minSize")}</span>
        <select
          className="h-9 rounded-control border border-line bg-surface px-2"
          value={minMb}
          disabled={status === "scanning"}
          onChange={(e) => {
            setMinMb(Number(e.target.value));
          }}
        >
          {MIN_SIZES_MB.map((mb) => (
            <option key={mb} value={mb}>
              {formatSize(mb * MB, locale)}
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
      <p className="text-[13px] text-muted">{t("largeFiles.scope")}</p>
    </div>
  );
}

function Scanning() {
  const { t } = useTranslation();
  const locale = useLocale();
  const { progress, cancel } = useLargeFilesStore();
  return (
    <div className="flex flex-col items-center gap-4 p-12 text-center" aria-busy="true">
      <p aria-live="polite">
        {t("largeFiles.scanning", {
          files: formatCount(progress?.scannedFiles ?? 0, locale),
          count: progress?.matched ?? 0,
        })}
      </p>
      <Button onClick={() => void cancel()}>{t("common.cancel")}</Button>
    </div>
  );
}

function Results() {
  const { t } = useTranslation();
  const locale = useLocale();
  const { files, matched, selected, setChecked, start } = useLargeFilesStore();
  const prepare = useCleanStore((s) => s.prepare);
  const cleaning = useCleanStore((s) => s.phase !== "idle");

  if (files.length === 0) {
    return (
      <EmptyState
        icon={<FileIcon size={28} />}
        title={t("largeFiles.emptyTitle")}
        description={t("largeFiles.emptyDescription")}
      />
    );
  }

  const items: ListItem[] = files.map((file: LargeFile) => {
    const { name, folder } = splitPath(file.path);
    return {
      id: file.path,
      name,
      note: folder,
      bytes: file.bytes,
      detail:
        file.accessedMs === null ? t("largeFiles.unknown") : formatDate(file.accessedMs, locale),
      sortValue: file.accessedMs ?? 0,
      checked: selected.has(file.path),
      onOpen: () => {
        void revealItemInDir(file.path);
      },
    };
  });
  const chosen = files.filter((f) => selected.has(f.path));
  const bytes = chosen.reduce((sum, f) => sum + f.bytes, 0);

  return (
    <>
      {matched > files.length && (
        <p className="border-b border-line px-6 py-2 text-[13px] text-muted">
          {t("largeFiles.truncated", { shown: files.length, count: matched })}
        </p>
      )}
      <ItemList
        items={items}
        label={t("nav.largeFiles")}
        detailLabel={t("largeFiles.lastAccess")}
        onToggle={setChecked}
      />
      <SelectionFooter
        bytes={bytes}
        count={chosen.length}
        destination="recycleBin"
        busy={cleaning}
        onClean={() => {
          void prepare(
            { items: chosen.map((f) => ({ path: f.path, kind: "largeFile" })) },
            () => void start(),
          );
        }}
      />
    </>
  );
}

/** Channel 5: files of the user profile above a minimum size, sent to the Recycle Bin. */
export function LargeFiles() {
  const { t } = useTranslation();
  const { status, error, start } = useLargeFilesStore();
  return (
    <div className="flex h-full flex-col">
      <Toolbar />
      {status === "scanning" && <Scanning />}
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
          icon={<FileIcon size={28} />}
          title={t("largeFiles.idleTitle")}
          description={t("largeFiles.idleDescription")}
        />
      )}
    </div>
  );
}
