import { formatSize } from "../lib/format";
import { cx } from "../lib/cx";

export interface SizeBadgeProps {
  bytes: number;
  locale: string;
  /** "strong" for totals; "muted" for secondary sizes. */
  tone?: "default" | "strong" | "muted";
  className?: string;
}

/** A byte size in tabular figures, right-aligned in lists. */
export function SizeBadge({ bytes, locale, tone = "default", className }: SizeBadgeProps) {
  return (
    <span
      className={cx(
        "inline-block text-right font-mono tabular-nums whitespace-nowrap",
        tone === "strong" && "font-semibold text-text",
        tone === "muted" && "text-muted",
        className,
      )}
    >
      {formatSize(bytes, locale)}
    </span>
  );
}
