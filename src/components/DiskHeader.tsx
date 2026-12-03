import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { useCleanStore } from "../features/clean/store";
import { useLocale } from "../i18n";
import { formatSize, ratio } from "../lib/format";
import { commands, queryKeys } from "../lib/tauri";
import { DiskIcon } from "./icons";
import { ProgressBar } from "./ProgressBar";
import { Skeleton } from "./Skeleton";
import { Tooltip } from "./Tooltip";

/** Free and total space of the system drive with a usage bar. Refreshed after each cleanup. */
export function DiskHeader() {
  const { t } = useTranslation();
  const locale = useLocale();
  const session = useCleanStore((state) => state.session);
  const { data, isPending, isError } = useQuery({
    queryKey: queryKeys.diskUsage,
    queryFn: () => commands.getDiskUsage(),
  });

  if (isPending) return <Skeleton className="h-9 w-64" />;
  if (isError) return <p className="text-muted">{t("disk.unavailable")}</p>;

  const used = data.totalBytes - data.freeBytes;
  const usedRatio = ratio(used, data.totalBytes);
  const label = t("disk.summary", {
    drive: data.drive,
    free: formatSize(data.freeBytes, locale),
    total: formatSize(data.totalBytes, locale),
  });

  const sessionTotal = session.freedBytes + session.recycledBytes;

  return (
    <div className="flex w-72 items-center gap-3">
      <DiskIcon className="shrink-0 text-muted" />
      <div className="min-w-0 flex-1">
        <p className="truncate text-[13px]">{label}</p>
        <ProgressBar
          role="meter"
          size="sm"
          label={t("disk.usage", { drive: data.drive })}
          value={usedRatio}
          tone={usedRatio > 0.9 ? "danger" : "accent"}
          className="mt-1"
        />
        {sessionTotal > 0 && (
          <Tooltip
            label={t("disk.sessionBreakdown", {
              freed: formatSize(session.freedBytes, locale),
              recycled: formatSize(session.recycledBytes, locale),
            })}
          >
            {/* Focusable so the breakdown tooltip is reachable by keyboard. */}
            {/* eslint-disable-next-line jsx-a11y/no-noninteractive-tabindex */}
            <p tabIndex={0} className="mt-1 truncate text-xs text-muted">
              {t("disk.sessionCleaned", { size: formatSize(sessionTotal, locale) })}
            </p>
          </Tooltip>
        )}
      </div>
    </div>
  );
}
