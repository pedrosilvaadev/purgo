import { cx } from "../lib/cx";

export interface ProgressBarProps {
  /** Fraction between 0 and 1. Omit (or pass `null`) for an indeterminate, animated bar. */
  value?: number | null;
  /** Accessible name. */
  label: string;
  /** `meter` for a measurement that is not a task in progress (disk usage). */
  role?: "progressbar" | "meter";
  /** Fill color. */
  tone?: "accent" | "danger";
  /** Track height. */
  size?: "sm" | "md";
  className?: string;
}

/** Progress or usage bar. Indeterminate bars have no `aria-valuenow`. */
export function ProgressBar({
  value = null,
  label,
  role = "progressbar",
  tone = "accent",
  size = "md",
  className,
}: ProgressBarProps) {
  const determinate = value !== null;
  const pct = determinate ? Math.round(Math.min(1, Math.max(0, value)) * 100) : 0;
  const fill = tone === "danger" ? "bg-danger" : "bg-accent";
  return (
    <div
      role={role}
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={determinate ? pct : undefined}
      className={cx(
        "overflow-hidden rounded-full bg-surface-2",
        size === "sm" ? "h-1.5" : "h-2",
        className,
      )}
    >
      {determinate ? (
        <div
          className={cx("h-full rounded-full transition-[width]", fill)}
          style={{ width: `${pct}%` }}
        />
      ) : (
        <div
          data-indeterminate=""
          className={cx(
            "h-full w-2/5 animate-indeterminate rounded-full motion-reduce:animate-none",
            fill,
          )}
        />
      )}
    </div>
  );
}
