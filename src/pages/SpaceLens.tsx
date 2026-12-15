import { useQuery } from "@tanstack/react-query";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { useTranslation } from "react-i18next";
import { Button, EmptyState } from "../components";
import { ChevronRightIcon, FolderIcon, PieIcon, WarningIcon } from "../components/icons";
import { Sunburst, nodeLabel, seriesColor } from "../components/Sunburst";
import { canOpen, useSpaceLensStore, type TreeNode } from "../features/spaceLens/store";
import { useLocale } from "../i18n";
import { formatSize, ratio } from "../lib/format";
import { commands, queryKeys } from "../lib/tauri";

function Breadcrumb() {
  const { t } = useTranslation();
  const { stack, back } = useSpaceLensStore();
  return (
    <nav
      aria-label={t("spaceLens.breadcrumb")}
      className="flex flex-wrap items-center gap-1 text-[13px]"
    >
      {stack.map((node, index) => {
        const last = index === stack.length - 1;
        return (
          <span key={node.path ?? index} className="flex items-center gap-1">
            {index > 0 && <ChevronRightIcon size={14} className="text-muted" />}
            <button
              type="button"
              aria-current={last ? "location" : undefined}
              disabled={last}
              className="rounded-control px-1.5 py-0.5 hover:bg-surface-2 disabled:font-semibold disabled:hover:bg-transparent"
              onClick={() => {
                back(index);
              }}
            >
              {node.name ?? node.path}
            </button>
          </span>
        );
      })}
    </nav>
  );
}

/** Ranked bars of the shown folder's children: the readable, keyboard-friendly view. */
function RankedList({ node }: { node: TreeNode }) {
  const { t } = useTranslation();
  const locale = useLocale();
  const open = useSpaceLensStore((s) => s.open);
  const largest = node.children[0]?.bytes ?? 0;
  const others = (count: number) => t("spaceLens.others", { count });

  return (
    <ul
      aria-label={t("spaceLens.contents", { name: node.name ?? "" })}
      className="flex flex-col gap-1"
    >
      {node.children.map((child, index) => {
        const label = nodeLabel(child, others);
        const share = Math.round(ratio(child.bytes, node.bytes) * 1000) / 10;
        return (
          <li key={child.path ?? `others-${String(index)}`} className="flex items-center gap-2">
            <span
              aria-hidden="true"
              className="size-2.5 shrink-0 rounded-full"
              style={{ background: seriesColor(index, child) }}
            />
            {canOpen(child) ? (
              <button
                type="button"
                className="min-w-0 flex-1 truncate rounded-control px-1 text-left hover:bg-surface-2"
                onClick={() => void open(child)}
              >
                {label}
              </button>
            ) : (
              <span className="min-w-0 flex-1 truncate px-1">{label}</span>
            )}
            <span className="hidden h-1.5 w-24 overflow-hidden rounded-full bg-surface-2 lg:block">
              <span
                className="block h-full rounded-full bg-accent"
                style={{ width: `${String(ratio(child.bytes, largest) * 100)}%` }}
              />
            </span>
            <span className="w-20 text-right font-mono tabular-nums">
              {formatSize(child.bytes, locale)}
            </span>
            <span className="w-12 text-right text-[13px] text-muted tabular-nums">{share}%</span>
            <span className="w-8">
              {child.path !== null && (
                <button
                  type="button"
                  aria-label={t("list.showInExplorerFor", { name: label })}
                  className="grid size-8 place-items-center rounded-control text-muted hover:bg-surface-2 hover:text-text"
                  onClick={() => void revealItemInDir(child.path ?? "")}
                >
                  <FolderIcon size={16} />
                </button>
              )}
            </span>
          </li>
        );
      })}
    </ul>
  );
}

function RootPicker() {
  const { t } = useTranslation();
  const { load, status, root } = useSpaceLensStore();
  const disk = useQuery({ queryKey: queryKeys.diskUsage, queryFn: () => commands.getDiskUsage() });
  const drive = disk.data?.drive;
  const busy = status === "loading";
  return (
    <div className="flex flex-wrap items-center gap-2">
      <Button
        variant={root === null && status !== "idle" ? "primary" : "secondary"}
        disabled={busy}
        onClick={() => void load(null)}
      >
        {t("spaceLens.profile")}
      </Button>
      {drive !== undefined && (
        <Button
          variant={root !== null ? "primary" : "secondary"}
          disabled={busy}
          onClick={() => void load(`${drive}\\`)}
        >
          {t("spaceLens.drive", { drive })}
        </Button>
      )}
    </div>
  );
}

/** Channel 8: sunburst disk map with drill-down, breadcrumb and "Show in Explorer". */
export function SpaceLens() {
  const { t } = useTranslation();
  const { status, stack, error, open, cancel, load, root } = useSpaceLensStore();
  const shown = stack[stack.length - 1];

  return (
    <div className="flex h-full flex-col">
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-line px-6 py-3">
        <RootPicker />
        {status === "loading" && (
          <span className="flex items-center gap-3">
            <span role="status">{t("spaceLens.loading")}</span>
            <Button size="sm" onClick={() => void cancel()}>
              {t("common.cancel")}
            </Button>
          </span>
        )}
      </div>
      {status === "error" && (
        <EmptyState
          icon={<WarningIcon size={28} />}
          title={t(`error.${error ?? "internal"}`)}
          action={<Button onClick={() => void load(root)}>{t("error.retry")}</Button>}
        />
      )}
      {status === "idle" && (
        <EmptyState
          icon={<PieIcon size={28} />}
          title={t("spaceLens.idleTitle")}
          description={t("spaceLens.idleDescription")}
        />
      )}
      {shown !== undefined && status !== "error" && (
        <div
          className="flex min-h-0 flex-1 flex-col gap-4 overflow-auto px-6 py-4"
          aria-busy={status === "loading"}
        >
          <Breadcrumb />
          <div className="flex flex-wrap items-start gap-8">
            <Sunburst root={shown} onOpen={(node) => void open(node)} />
            <div className="min-w-72 flex-1">
              <RankedList node={shown} />
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
