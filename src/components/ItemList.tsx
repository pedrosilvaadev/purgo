import { useVirtualizer } from "@tanstack/react-virtual";
import { useEffect, useId, useMemo, useRef, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { useLocale } from "../i18n";
import { cx } from "../lib/cx";
import { Checkbox } from "./Checkbox";
import { ChevronRightIcon, FolderIcon } from "./icons";
import { SizeBadge } from "./SizeBadge";
import { Tooltip } from "./Tooltip";

export interface ListItem {
  id: string;
  name: string;
  note?: string | undefined;
  bytes: number;
  /** Value of the optional extra column (see `detailLabel`). */
  detail?: ReactNode;
  /** Numeric value behind `detail` (e.g. a timestamp); enables sorting by that column. */
  sortValue?: number | undefined;
  checked: boolean;
  /** Mixed state: checked, but some of the inside items are left out. */
  indeterminate?: boolean;
  disabled?: boolean;
  /** Makes the row expandable. The button gets `aria-expanded`. */
  expand?: { expanded: boolean; label: string; onToggle: () => void } | undefined;
  /**
   * Content shown under the row while expanded, in a box of exactly `height` pixels (it scrolls
   * inside). A known height keeps the virtual list free of per-row measuring.
   */
  panel?: { node: ReactNode; height: number } | undefined;
  /** Warning icons (admin rights, app running...). */
  badges?: ReactNode;
  /** Opens the item in Explorer (double click or the folder button). */
  onOpen?: (() => void) | undefined;
}

export interface ItemListProps {
  items: readonly ListItem[];
  label: string;
  /** Header of an extra column shown before the size, e.g. "Last access". */
  detailLabel?: string | undefined;
  onToggle: (ids: readonly string[], checked: boolean) => void;
}

const ROW_HEIGHT = 60;

type SortKey = "name" | "size" | "detail";
type SortDir = "asc" | "desc";

const DEFAULT_DIR: Record<SortKey, SortDir> = { name: "asc", size: "desc", detail: "desc" };

function sortItems(
  items: readonly ListItem[],
  key: SortKey,
  dir: SortDir,
  locale: string,
): ListItem[] {
  const byName = (a: ListItem, b: ListItem) =>
    a.name.localeCompare(b.name, locale, { sensitivity: "base", numeric: true });
  const sign = dir === "asc" ? 1 : -1;
  const value = (i: ListItem) => (key === "size" ? i.bytes : (i.sortValue ?? 0));
  return [...items].sort((a, b) => {
    if (key === "name") return sign * byName(a, b) || a.id.localeCompare(b.id);
    return sign * (value(a) - value(b)) || byName(a, b) || a.id.localeCompare(b.id);
  });
}

interface SortHeaderProps {
  column: SortKey;
  label: string;
  sort: { key: SortKey; dir: SortDir };
  onSort: (key: SortKey) => void;
  className?: string;
}

function SortHeader({ column, label, sort, onSort, className }: SortHeaderProps) {
  const { t } = useTranslation();
  const active = sort.key === column;
  const ariaLabel = !active
    ? t("list.sortBy", { column: label })
    : t(sort.dir === "asc" ? "list.sortedAsc" : "list.sortedDesc", { column: label });
  return (
    <div className={className}>
      <button
        type="button"
        aria-label={ariaLabel}
        className={cx(
          "inline-flex items-center gap-1 rounded-control hover:text-text",
          active && "text-text",
        )}
        onClick={() => {
          onSort(column);
        }}
      >
        {label}
        <span aria-hidden className="w-3 text-[11px]">
          {active ? (sort.dir === "asc" ? "▲" : "▼") : ""}
        </span>
      </button>
    </div>
  );
}

/**
 * Checkable list of items, sorted by size (largest first) until the user picks another column
 * in the header. Virtualized: only the rows in view are in the DOM, so lists with thousands of
 * items stay fast (PLAN.md section 2).
 */
export function ItemList({ items, label, detailLabel, onToggle }: ItemListProps) {
  const { t } = useTranslation();
  const locale = useLocale();
  const scrollRef = useRef<HTMLDivElement>(null);
  const [sort, setSort] = useState<{ key: SortKey; dir: SortDir }>({ key: "size", dir: "desc" });
  const detailSortable = items.every((i) => i.sortValue !== undefined);
  const sorted = useMemo(
    () => sortItems(items, sort.key, sort.dir, locale),
    [items, sort.key, sort.dir, locale],
  );
  const onSort = (key: SortKey) => {
    setSort((cur) =>
      cur.key === key
        ? { key, dir: cur.dir === "asc" ? "desc" : "asc" }
        : { key, dir: DEFAULT_DIR[key] },
    );
  };
  const listId = useId();
  const panelId = (itemId: string) => `${listId}-panel-${itemId}`;
  const hasExpand = items.some((i) => i.expand !== undefined);
  const selectable = sorted.filter((i) => !i.disabled);
  const checkedCount = selectable.filter((i) => i.checked).length;

  // eslint-disable-next-line react-hooks/incompatible-library -- the virtualizer is meant to be used this way
  const virtualizer = useVirtualizer({
    count: sorted.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: (index) => ROW_HEIGHT + (sorted[index]?.panel?.height ?? 0),
    getItemKey: (index) => sorted[index]?.id ?? index,
    overscan: 8,
    // Lets the first rows render before layout is measured (and in tests).
    initialRect: { width: 800, height: 600 },
  });

  // Rows grow when a panel opens or changes height: forget the cached sizes.
  const layoutKey = sorted.map((i) => `${i.id}:${i.panel?.height ?? 0}`).join("|");
  useEffect(() => {
    virtualizer.measure();
  }, [virtualizer, layoutKey]);

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex h-10 shrink-0 items-center gap-3 border-b border-line px-6 text-[13px] text-muted">
        {hasExpand && <span aria-hidden className="size-7 shrink-0" />}
        <Checkbox
          checked={selectable.length > 0 && checkedCount === selectable.length}
          indeterminate={checkedCount > 0 && checkedCount < selectable.length}
          disabled={selectable.length === 0}
          onCheckedChange={(checked) => {
            onToggle(
              selectable.map((i) => i.id),
              checked,
            );
          }}
          aria-label={t("list.selectAll")}
        />
        <SortHeader
          column="name"
          label={t("list.name")}
          sort={sort}
          onSort={onSort}
          className="flex-1"
        />
        {detailLabel !== undefined &&
          (detailSortable ? (
            <SortHeader
              column="detail"
              label={detailLabel}
              sort={sort}
              onSort={onSort}
              className="w-32"
            />
          ) : (
            <span className="w-32">{detailLabel}</span>
          ))}
        <SortHeader
          column="size"
          label={t("list.size")}
          sort={sort}
          onSort={onSort}
          className="flex w-24 justify-end"
        />
        <span className="w-8" />
      </div>
      <div ref={scrollRef} className="min-h-0 flex-1 overflow-auto">
        <div
          role="list"
          aria-label={label}
          className="relative"
          style={{ height: virtualizer.getTotalSize() }}
        >
          {virtualizer.getVirtualItems().map((row) => {
            const item = sorted[row.index];
            if (item === undefined) return null;
            return (
              <div
                key={item.id}
                role="listitem"
                className={cx(
                  "absolute inset-x-0 border-b border-line",
                  item.disabled && "opacity-60",
                )}
                style={{ height: row.size, transform: `translateY(${row.start}px)` }}
              >
                <div
                  className="flex items-center gap-3 px-6 hover:bg-surface-2"
                  style={{ height: ROW_HEIGHT }}
                  onDoubleClick={item.onOpen}
                >
                  {item.expand === undefined ? (
                    hasExpand && <span aria-hidden className="size-7 shrink-0" />
                  ) : (
                    <button
                      type="button"
                      aria-expanded={item.expand.expanded}
                      aria-label={item.expand.label}
                      aria-controls={item.panel === undefined ? undefined : panelId(item.id)}
                      className="grid size-7 shrink-0 place-items-center rounded-control text-muted hover:bg-surface hover:text-text"
                      onClick={item.expand.onToggle}
                    >
                      <ChevronRightIcon
                        size={16}
                        className={cx(
                          "transition-transform motion-reduce:transition-none",
                          item.expand.expanded && "rotate-90",
                        )}
                      />
                    </button>
                  )}
                  <Checkbox
                    checked={item.checked}
                    indeterminate={item.indeterminate ?? false}
                    disabled={item.disabled}
                    onCheckedChange={(checked) => {
                      onToggle([item.id], checked);
                    }}
                    aria-label={item.name}
                  />
                  <div className="min-w-0 flex-1">
                    <p className="truncate font-medium" title={item.name}>
                      {item.name}
                    </p>
                    {item.note !== undefined && (
                      <p className="truncate text-[13px] text-muted" title={item.note}>
                        {item.note}
                      </p>
                    )}
                  </div>
                  {item.badges}
                  {detailLabel !== undefined && (
                    <span className="w-32 text-[13px] text-muted tabular-nums">{item.detail}</span>
                  )}
                  <SizeBadge bytes={item.bytes} locale={locale} className="w-24" />
                  <span className="w-8">
                    {item.onOpen !== undefined && (
                      <Tooltip label={t("list.showInExplorer")}>
                        <button
                          type="button"
                          aria-label={t("list.showInExplorerFor", { name: item.name })}
                          className="grid size-8 place-items-center rounded-control text-muted hover:bg-surface hover:text-text"
                          onClick={item.onOpen}
                        >
                          <FolderIcon size={16} />
                        </button>
                      </Tooltip>
                    )}
                  </span>
                </div>
                {item.panel !== undefined && (
                  <div
                    id={panelId(item.id)}
                    className="overflow-auto px-6 pb-2"
                    style={{ height: item.panel.height }}
                  >
                    {item.panel.node}
                  </div>
                )}
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}
