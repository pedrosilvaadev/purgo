import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { useTranslation } from "react-i18next";
import { Button, EmptyState, RiskBadge, Skeleton, Tooltip } from "../components";
import { AdminBanner } from "../components/AdminBanner";
import { CategoryChildrenPanel, childrenPanelHeight } from "../components/CategoryChildrenPanel";
import { ItemList, type ListItem } from "../components/ItemList";
import { CheckIcon, LockIcon, SparkleIcon, WarningIcon } from "../components/icons";
import { SelectionFooter } from "../components/SelectionFooter";
import { useCleanStore } from "../features/clean/store";
import { plannedBytes, useScanStore, type CategoryResult } from "../features/scan/store";
import { dataKey } from "../i18n";
import type { Group } from "../lib/bindings";

/** Categories that can be checked: something was found, or the cleanup is API/command driven. */
export function isCleanable(c: CategoryResult): boolean {
  return c.bytes > 0 || c.mode === "recycleBin" || c.mode === "command";
}

function Badges({ category }: { category: CategoryResult }) {
  const { t } = useTranslation();
  return (
    <span className="flex items-center gap-1">
      <RiskBadge risk={category.risk} />
      {category.requiresAdmin && (
        <Tooltip label={t("warning.requiresAdmin")}>
          <span
            role="img"
            aria-label={t("warning.requiresAdmin")}
            className="grid size-7 place-items-center rounded-control text-muted"
          >
            <LockIcon size={16} />
          </span>
        </Tooltip>
      )}
      {category.blockedByProcess !== null && (
        <Tooltip label={t("warning.appRunning", { app: category.blockedByProcess })}>
          <span
            role="img"
            aria-label={t("warning.appRunning", { app: category.blockedByProcess })}
            className="grid size-7 place-items-center rounded-control text-warning"
          >
            <WarningIcon size={16} />
          </span>
        </Tooltip>
      )}
    </span>
  );
}

function NotScanned() {
  const { t } = useTranslation();
  const startScan = useScanStore((s) => s.startScan);
  return (
    <EmptyState
      icon={<SparkleIcon size={28} />}
      title={t("list.notScannedTitle")}
      description={t("list.notScannedDescription")}
      action={
        <Button variant="primary" onClick={() => void startScan()}>
          {t("smartScan.analyze")}
        </Button>
      }
    />
  );
}

function Loading() {
  const { t } = useTranslation();
  return (
    <div className="flex flex-col gap-3 p-6" aria-busy="true">
      <p className="sr-only" aria-live="polite">
        {t("smartScan.scanning")}
      </p>
      {Array.from({ length: 6 }, (_, i) => (
        <Skeleton key={i} className="h-12 w-full" />
      ))}
    </div>
  );
}

/** Channels 1 to 4: the categories of one group with the cleanup flow. */
export function CategoryList({ group }: { group: Group }) {
  const { t } = useTranslation();
  const {
    status,
    results,
    selected,
    setChecked,
    error,
    startScan,
    expanded,
    children,
    excluded,
    toggleExpanded,
    loadChildren,
    setChildChecked,
    selectionFor,
  } = useScanStore();
  const prepare = useCleanStore((s) => s.prepare);
  const cleaning = useCleanStore((s) => s.phase !== "idle");

  if (status === "scanning") return <Loading />;
  if (status === "error") {
    return (
      <EmptyState
        icon={<WarningIcon size={28} />}
        title={t(`error.${error ?? "internal"}`)}
        action={<Button onClick={() => void startScan()}>{t("error.retry")}</Button>}
      />
    );
  }
  if (status === "idle") return <NotScanned />;

  const categories = results.filter((r) => r.group === group);
  if (!categories.some(isCleanable)) {
    return (
      <EmptyState
        icon={<CheckIcon size={28} />}
        title={t("list.emptyTitle")}
        description={t("list.emptyDescription")}
      />
    );
  }

  const items: ListItem[] = categories.map((c) => {
    const path = c.paths[0];
    const name = t(dataKey(c.nameKey));
    // Only folders whose contents are listed child by child can be expanded.
    const expandable = c.mode === "contents" && c.bytes > 0;
    const isExpanded = expandable && expanded.has(c.id);
    const checked = selected.has(c.id);
    return {
      id: c.id,
      name,
      indeterminate: checked && (excluded[c.id]?.size ?? 0) > 0,
      expand: expandable
        ? {
            expanded: isExpanded,
            label: t(isExpanded ? "children.collapse" : "children.expand", { name }),
            onToggle: () => {
              toggleExpanded(c.id);
            },
          }
        : undefined,
      panel: isExpanded
        ? {
            height: childrenPanelHeight(children[c.id]),
            node: (
              <CategoryChildrenPanel
                name={name}
                state={children[c.id]}
                categoryChecked={checked}
                excluded={excluded[c.id]}
                onToggle={(childPath, on) => {
                  setChildChecked(c.id, childPath, on);
                }}
                onRetry={() => void loadChildren(c.id)}
              />
            ),
          }
        : undefined,
      note: c.noteKey === null ? undefined : t(dataKey(c.noteKey)),
      bytes: c.bytes,
      checked,
      disabled: !isCleanable(c),
      badges: <Badges category={c} />,
      onOpen:
        path === undefined
          ? undefined
          : () => {
              void revealItemInDir(path);
            },
    };
  });
  const chosen = categories.filter((c) => selected.has(c.id) && isCleanable(c));
  const bytes = chosen.reduce((sum, c) => sum + plannedBytes(c, children[c.id], excluded[c.id]), 0);

  return (
    <div className="flex h-full flex-col">
      {categories.some((c) => c.requiresAdmin && isCleanable(c)) && <AdminBanner />}
      <ItemList items={items} label={t(`group.${group}`)} onToggle={setChecked} />
      <SelectionFooter
        bytes={bytes}
        count={chosen.length}
        // Catalog categories are caches: deleting them for real is what frees space.
        destination="permanent"
        busy={cleaning}
        onClean={() => {
          void prepare(selectionFor(chosen.map((c) => c.id)), () => void startScan());
        }}
      />
    </div>
  );
}
