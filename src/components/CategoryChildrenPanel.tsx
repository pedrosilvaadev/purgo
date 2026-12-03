import { useTranslation } from "react-i18next";
import type { ChildrenState } from "../features/scan/store";
import { useLocale } from "../i18n";
import { cx } from "../lib/cx";
import { formatDate } from "../lib/format";
import { Button } from "./Button";
import { Checkbox } from "./Checkbox";
import { SizeBadge } from "./SizeBadge";
import { Skeleton } from "./Skeleton";

const CHILD_ROW = 40;
const MAX_VISIBLE_ROWS = 7;

/** Height of the box under an expanded category row, for the virtual list. */
export function childrenPanelHeight(state: ChildrenState | undefined): number {
  if (state?.status === "ready") {
    const { entries, othersCount } = state.data;
    const rows = Math.max(1, entries.length + (othersCount > 0 ? 1 : 0));
    // Rows, the group's pt-1 (4px) and the panel's pb-2 (8px).
    return Math.min(rows, MAX_VISIBLE_ROWS) * CHILD_ROW + 12;
  }
  // Loading and error states: their pt-2 (8px) plus the panel's pb-2 (8px) around the content.
  const rows = state?.status === "error" ? 2 : 3;
  return rows * CHILD_ROW + 8;
}

export interface CategoryChildrenPanelProps {
  name: string;
  state: ChildrenState | undefined;
  /** Children are only editable while their category is checked. */
  categoryChecked: boolean;
  excluded: ReadonlySet<string> | undefined;
  onToggle: (path: string, checked: boolean) => void;
  onRetry: () => void;
}

/** What a category would clean, one line per child, with a checkbox to leave a child out. */
export function CategoryChildrenPanel({
  name,
  state,
  categoryChecked,
  excluded,
  onToggle,
  onRetry,
}: CategoryChildrenPanelProps) {
  const { t } = useTranslation();
  const locale = useLocale();

  if (state === undefined || state.status === "loading") {
    return (
      <div className="flex flex-col gap-2 pt-2" aria-busy="true">
        <p className="sr-only" aria-live="polite">
          {t("children.loading")}
        </p>
        {Array.from({ length: 3 }, (_, i) => (
          <Skeleton key={i} className="h-8 w-full" />
        ))}
      </div>
    );
  }

  if (state.status === "error") {
    return (
      <div className="flex flex-col items-start gap-2 pt-2">
        <p role="alert" className="text-warning">
          {t("children.error")}
        </p>
        <Button size="sm" onClick={onRetry}>
          {t("error.retry")}
        </Button>
      </div>
    );
  }

  const { entries, othersCount, othersBytes } = state.data;
  if (entries.length === 0) {
    return <p className="pt-2 text-[13px] text-muted">{t("children.empty")}</p>;
  }

  return (
    <div role="group" aria-label={t("children.listLabel", { name })} className="pt-1">
      {entries.map((entry) => (
        <div
          key={entry.path}
          className={cx(
            "flex items-center gap-3 rounded-control px-2 hover:bg-surface-2",
            !categoryChecked && "opacity-60",
          )}
          style={{ height: CHILD_ROW }}
        >
          <Checkbox
            checked={categoryChecked && excluded?.has(entry.path) !== true}
            disabled={!categoryChecked}
            onCheckedChange={(checked) => {
              onToggle(entry.path, checked);
            }}
            aria-label={entry.name}
          />
          <span className="min-w-0 flex-1 truncate" title={entry.path}>
            {entry.name}
          </span>
          <span className="w-32 text-[13px] text-muted tabular-nums">
            {entry.modifiedMs === null ? "" : formatDate(entry.modifiedMs, locale)}
          </span>
          <SizeBadge bytes={entry.bytes} locale={locale} className="w-24" />
        </div>
      ))}
      {othersCount > 0 && (
        <div
          className="flex items-center gap-3 px-2 text-muted"
          style={{ height: CHILD_ROW }}
          title={t("children.othersHint")}
        >
          <span className="size-4 shrink-0" aria-hidden />
          <span className="min-w-0 flex-1 truncate">
            {t("children.others", { count: othersCount })}
          </span>
          <span className="w-32" />
          <SizeBadge bytes={othersBytes} locale={locale} tone="muted" className="w-24" />
        </div>
      )}
    </div>
  );
}
