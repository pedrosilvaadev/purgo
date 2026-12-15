import { useEffect, useId, useRef, type ReactNode } from "react";

export interface DialogProps {
  title: ReactNode;
  children: ReactNode;
  footer?: ReactNode;
  /** Called on Esc. Omit to make the dialog impossible to dismiss (e.g. while cleaning). */
  onDismiss?: (() => void) | undefined;
}

const FOCUSABLE =
  "button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), [tabindex]:not([tabindex='-1'])";

/** Modal dialog: traps Tab inside, closes on Esc and returns focus when it closes. */
export function Dialog({ title, children, footer, onDismiss }: DialogProps) {
  const titleId = useId();
  const panel = useRef<HTMLDivElement>(null);
  const dismiss = useRef(onDismiss);

  useEffect(() => {
    dismiss.current = onDismiss;
  }, [onDismiss]);

  // The focused control can vanish when the dialog changes phase (confirm, cleaning, result):
  // bring focus back inside instead of leaving it on the page behind.
  useEffect(() => {
    const root = panel.current;
    if (root && document.activeElement === document.body) {
      (root.querySelector<HTMLElement>(FOCUSABLE) ?? root).focus();
    }
  });

  useEffect(() => {
    const previous = document.activeElement as HTMLElement | null;
    const first = panel.current?.querySelector<HTMLElement>(FOCUSABLE);
    (first ?? panel.current)?.focus();

    const onKeyDown = (event: KeyboardEvent) => {
      const root = panel.current;
      if (!root) return;
      if (event.key === "Escape" && dismiss.current) {
        // Esc on a HoldButton only cancels the hold.
        if (event.defaultPrevented) return;
        event.preventDefault();
        dismiss.current();
        return;
      }
      if (event.key !== "Tab") return;
      const focusable = [...root.querySelectorAll<HTMLElement>(FOCUSABLE)];
      const head = focusable[0];
      const tail = focusable[focusable.length - 1];
      if (!head || !tail) return;
      if (!root.contains(document.activeElement)) {
        event.preventDefault();
        (event.shiftKey ? tail : head).focus();
        return;
      }
      if (event.shiftKey && document.activeElement === head) {
        event.preventDefault();
        tail.focus();
      } else if (!event.shiftKey && document.activeElement === tail) {
        event.preventDefault();
        head.focus();
      }
    };
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("keydown", onKeyDown);
      previous?.focus();
    };
  }, []);

  return (
    <div className="fixed inset-0 z-40 grid place-items-center bg-bg/70 p-6 backdrop-blur-sm">
      <div
        ref={panel}
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        tabIndex={-1}
        className="flex max-h-[calc(100dvh-3rem)] w-full max-w-xl flex-col glass rounded-card border border-line shadow-card"
      >
        <h2 id={titleId} className="border-b border-line px-5 py-4 text-[17px] font-semibold">
          {title}
        </h2>
        <div className="min-h-0 flex-1 overflow-auto px-5 py-4">{children}</div>
        {footer !== undefined && (
          <div className="flex items-start justify-end gap-3 border-t border-line px-5 py-4">
            {footer}
          </div>
        )}
      </div>
    </div>
  );
}
