import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { Button, EmptyState } from "../components";
import { TrashIcon, WarningIcon } from "../components/icons";
import { useCleanStore } from "../features/clean/store";
import { useLocale } from "../i18n";
import { formatCount, formatSize } from "../lib/format";
import { commands, queryKeys } from "../lib/tauri";

/** Catalog id of the "empty the Recycle Bin" category. */
export const RECYCLE_BIN_CATEGORY = "recycle-bin";

/**
 * Recycle Bin screen: size and item count, and "Empty" through the usual clean plan, so the
 * dialog asks for a hold (it is permanent), dry-run applies and the run goes to history.
 */
export function RecycleBin() {
  const { t } = useTranslation();
  const locale = useLocale();
  const client = useQueryClient();
  const prepare = useCleanStore((s) => s.prepare);
  const cleaning = useCleanStore((s) => s.phase !== "idle");
  const usage = useQuery({
    queryKey: queryKeys.recycleBin,
    queryFn: () => commands.getRecycleBin(),
  });

  if (usage.isError) {
    return (
      <EmptyState
        icon={<WarningIcon size={28} />}
        title={t("recycleBinPage.error")}
        action={<Button onClick={() => void usage.refetch()}>{t("error.retry")}</Button>}
      />
    );
  }
  if (usage.data === undefined) {
    return (
      <p role="status" className="p-12 text-center text-muted">
        {t("recycleBinPage.loading")}
      </p>
    );
  }

  const { bytes, items } = usage.data;
  const empty = items === 0;
  return (
    <div className="flex h-full flex-col items-center justify-center gap-6 p-12 text-center">
      <span className="grid size-16 place-items-center rounded-full bg-surface-2 text-muted">
        <TrashIcon size={32} />
      </span>
      {empty ? (
        <div>
          <h2 className="font-display text-xl font-semibold">{t("recycleBinPage.emptyTitle")}</h2>
          <p className="mt-1 text-muted">{t("recycleBinPage.emptyDescription")}</p>
        </div>
      ) : (
        <div>
          <p className="text-gradient font-mono text-4xl font-semibold tabular-nums">
            {formatSize(bytes, locale)}
          </p>
          <p className="mt-1 text-muted">
            {t("recycleBinPage.items", { count: items, formatted: formatCount(items, locale) })}
          </p>
          <p className="mx-auto mt-4 max-w-md text-[13px] text-muted">
            {t("recycleBinPage.warning")}
          </p>
        </div>
      )}
      <div className="flex gap-3">
        <Button onClick={() => void usage.refetch()} disabled={usage.isFetching}>
          {t("common.refresh")}
        </Button>
        {!empty && (
          <Button
            variant="danger"
            disabled={cleaning}
            onClick={() => {
              void prepare({ categories: [RECYCLE_BIN_CATEGORY] }, () => {
                void client.invalidateQueries({ queryKey: queryKeys.recycleBin });
              });
            }}
          >
            {t("recycleBinPage.empty")}
          </Button>
        )}
      </div>
    </div>
  );
}
