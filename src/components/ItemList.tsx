import { useVirtualizer } from "@tanstack/react-virtual";
import { useRef, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { useLocale } from "../i18n";
import { cx } from "../lib/cx";
import { Checkbox } from "./Checkbox";
import { FolderIcon } from "./icons";
import { SizeBadge } from "./SizeBadge";
import { Tooltip } from "./Tooltip";

export interface ListItem {
  id: string;
  name: string;
  note?: string | undefined;
  bytes: number;
  /** Value of the optional extra column (see `detailLabel`). */
  detail?: ReactNode;
  checked: boolean;
  disabled?: boolean;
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

/**
 * Checkable list of items sorted by size, largest first. Virtualized: only the rows in view
 * are in the DOM, so lists with thousands of items stay fast (PLAN.md section 2).
 */
export function ItemList({ items, label, detailLabel, onToggle }: ItemListProps) {
  const { t } = useTranslation();
  const locale = useLocale();
  const scrollRef = useRef<HTMLDivElement>(null);
  const sorted = [...items].sort((a, b) => b.bytes - a.bytes);
  const selectable = sorted.filter((i) => !i.disabled);
  const checkedCount = selectable.filter((i) => i.checked).length;

  // eslint-disable-next-line react-hooks/incompatible-library -- the virtualizer is meant to be used this way
  const virtualizer = useVirtualizer({
    count: sorted.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => ROW_HEIGHT,
    overscan: 8,
    // Lets the first rows render before layout is measured (and in tests).
    initialRect: { width: 800, height: 600 },
  });

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex h-10 shrink-0 items-center gap-3 border-b border-line px-6 text-[13px] text-muted">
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
        <span className="flex-1">{t("list.name")}</span>
        {detailLabel !== undefined && <span className="w-32">{detailLabel}</span>}
        <span className="w-24 text-right">{t("list.size")}</span>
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
                  "absolute inset-x-0 flex items-center gap-3 border-b border-line px-6",
                  "hover:bg-surface-2",
                  item.disabled && "opacity-60",
                )}
                style={{ height: row.size, transform: `translateY(${row.start}px)` }}
                onDoubleClick={item.onOpen}
              >
                <Checkbox
                  checked={item.checked}
                  disabled={item.disabled}
                  onCheckedChange={(checked) => {
                    onToggle([item.id], checked);
                  }}
                  aria-label={item.name}
                />
                <div className="min-w-0 flex-1">
                  <p className="truncate font-medium">{item.name}</p>
                  {item.note !== undefined && (
                    <p className="truncate text-[13px] text-muted">{item.note}</p>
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
            );
          })}
        </div>
      </div>
    </div>
  );
}
