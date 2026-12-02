import { cx } from "../lib/cx";

/** Loading placeholder. Hidden from assistive technology: pair it with an aria-live message. */
export function Skeleton({ className }: { className?: string }) {
  return (
    <div
      aria-hidden="true"
      className={cx(
        "animate-pulse rounded-control bg-surface-2 motion-reduce:animate-none",
        className,
      )}
    />
  );
}
