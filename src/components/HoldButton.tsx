import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { cx } from "../lib/cx";

/** How long the button must be held to confirm a permanent deletion (PLAN.md section 4). */
export const HOLD_MS = 1500;

export interface HoldButtonProps {
  children: ReactNode;
  /** Explains the gesture, e.g. "Hold for 1.5 s". Read by screen readers. */
  hint: ReactNode;
  onComplete: () => void;
  disabled?: boolean;
  className?: string;
}

/**
 * Confirms a destructive action only after it is held for 1.5 s, with a progress bar. A single
 * click does nothing. Keyboard: hold Space or Enter. Releasing early, leaving the button or
 * pressing Esc cancels.
 */
export function HoldButton({ children, hint, onComplete, disabled, className }: HoldButtonProps) {
  const hintId = useId();
  const [holding, setHolding] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const done = useRef(false);

  const stop = () => {
    if (timer.current !== null) clearTimeout(timer.current);
    timer.current = null;
    setHolding(false);
  };

  const start = () => {
    if (disabled || timer.current !== null || done.current) return;
    setHolding(true);
    timer.current = setTimeout(() => {
      timer.current = null;
      done.current = true;
      setHolding(false);
      onComplete();
    }, HOLD_MS);
  };

  useEffect(
    () => () => {
      if (timer.current !== null) clearTimeout(timer.current);
    },
    [],
  );

  return (
    <span className="inline-flex flex-col items-stretch gap-1">
      <button
        type="button"
        disabled={disabled}
        aria-describedby={hintId}
        className={cx(
          "relative isolate inline-flex h-10 items-center justify-center overflow-hidden rounded-control px-5",
          "bg-danger font-semibold text-on-danger select-none disabled:cursor-not-allowed disabled:opacity-50",
          className,
        )}
        onPointerDown={(e) => {
          if (e.button > 0) return;
          start();
        }}
        onPointerUp={stop}
        onPointerLeave={stop}
        onPointerCancel={stop}
        onContextMenu={(e) => {
          e.preventDefault();
        }}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            // While holding, Esc only cancels the hold (the dialog stays open).
            if (timer.current !== null) e.preventDefault();
            stop();
            return;
          }
          if (e.key === " " || e.key === "Enter") {
            // A held key repeats keydown: start only once, and never let the browser "click".
            e.preventDefault();
            if (!e.repeat) start();
          }
        }}
        onKeyUp={(e) => {
          if (e.key === " " || e.key === "Enter") stop();
        }}
        onBlur={stop}
        onClick={(e) => {
          e.preventDefault();
        }}
      >
        <span
          aria-hidden="true"
          data-testid="hold-progress"
          data-essential-motion=""
          className="absolute inset-y-0 left-0 -z-10 bg-danger-hover"
          style={{
            width: holding ? "100%" : "0%",
            transition: holding ? `width ${HOLD_MS}ms linear` : "none",
          }}
        />
        {children}
      </button>
      <span id={hintId} className="text-center text-xs text-muted">
        {hint}
      </span>
    </span>
  );
}
