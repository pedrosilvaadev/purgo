import { hierarchy, partition, type HierarchyRectangularNode } from "d3-hierarchy";
import { arc } from "d3-shape";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { canOpen, type TreeNode } from "../features/spaceLens/store";
import { useLocale } from "../i18n";
import { formatSize, ratio } from "../lib/format";

/** Categorical slots for the root's children, in fixed order (see the dataviz palette). */
export const SERIES_SLOTS = 6;

/** Color of a top-level child: its slot while there are slots, gray after and for "others". */
export function seriesColor(index: number, node: TreeNode): string {
  if (node.name === null || index >= SERIES_SLOTS) return "var(--lw-series-other)";
  return `var(--lw-series-${String(index + 1)})`;
}

export function nodeLabel(node: TreeNode, othersLabel: (count: number) => string): string {
  return node.name ?? othersLabel(node.merged);
}

type Arc = HierarchyRectangularNode<TreeNode>;

const SIZE = 420;
const RADIUS = SIZE / 2;
/** Empty middle holding the center label. */
const HOLE = RADIUS * 0.32;

export interface SunburstProps {
  root: TreeNode;
  onOpen: (node: TreeNode) => void;
}

/**
 * Sunburst of a size tree: one ring per level, each top-level slice in its categorical color,
 * deeper rings lighter. Mouse only: the ranked list next to it is the keyboard and screen
 * reader version, so the SVG is hidden from assistive technology.
 */
export function Sunburst({ root, onOpen }: SunburstProps) {
  const { t } = useTranslation();
  const locale = useLocale();
  const [hovered, setHovered] = useState<TreeNode | null>(null);
  const others = (count: number) => t("spaceLens.others", { count });

  const arcs = useMemo(() => {
    const h = hierarchy(root, (n) => n.children).sum((n) => (n.children.length > 0 ? 0 : n.bytes));
    const levels = h.height + 1;
    const ring = (RADIUS - HOLE) / Math.max(levels - 1, 1);
    return partition<TreeNode>()
      .size([2 * Math.PI, levels])(h)
      .descendants()
      .filter((d) => d.depth > 0 && d.x1 - d.x0 > 0.004)
      .map((d) => ({ d, inner: HOLE + (d.depth - 1) * ring, outer: HOLE + d.depth * ring }));
  }, [root]);

  const draw = arc<{ d: Arc; inner: number; outer: number }>()
    .startAngle((a) => a.d.x0)
    .endAngle((a) => a.d.x1)
    .innerRadius((a) => a.inner)
    .outerRadius((a) => a.outer - 1)
    .padAngle(0.004)
    .cornerRadius(2);

  const shown = hovered ?? root;
  return (
    <div className="relative" style={{ width: SIZE, height: SIZE }}>
      <svg
        aria-hidden="true"
        width={SIZE}
        height={SIZE}
        viewBox={`${String(-RADIUS)} ${String(-RADIUS)} ${String(SIZE)} ${String(SIZE)}`}
        onMouseLeave={() => {
          setHovered(null);
        }}
      >
        {arcs.map((a) => {
          const top = a.d.ancestors().find((n) => n.depth === 1) ?? a.d;
          const index = top.parent?.children?.indexOf(top) ?? 0;
          const node = a.d.data;
          const openable = canOpen(node);
          return (
            <path
              key={`${String(a.d.depth)}:${node.path ?? `others-${String(a.d.x0)}`}`}
              d={draw(a) ?? undefined}
              fill={seriesColor(index, top.data)}
              fillOpacity={Math.max(1 - (a.d.depth - 1) * 0.2, 0.35)}
              stroke="var(--lw-surface)"
              strokeWidth={2}
              className={
                openable
                  ? "cursor-pointer hover:opacity-90 hover:[filter:drop-shadow(0_0_6px_var(--lw-glow-color))]"
                  : undefined
              }
              onMouseEnter={() => {
                setHovered(node);
              }}
              onClick={
                openable
                  ? () => {
                      onOpen(node);
                    }
                  : undefined
              }
            />
          );
        })}
      </svg>
      <div className="pointer-events-none absolute inset-0 grid place-items-center">
        <div className="max-w-36 text-center">
          <p className="truncate text-[13px] text-muted">{nodeLabel(shown, others)}</p>
          <p className="font-mono text-xl font-semibold tabular-nums">
            {formatSize(shown.bytes, locale)}
          </p>
          {shown !== root && (
            <p className="text-[13px] text-muted tabular-nums">
              {t("spaceLens.share", {
                percent: Math.round(ratio(shown.bytes, root.bytes) * 1000) / 10,
              })}
            </p>
          )}
        </div>
      </div>
    </div>
  );
}
