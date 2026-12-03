import {
  cloneElement,
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type HTMLAttributes,
  type ReactElement,
  type ReactNode,
} from "react";
import { createPortal } from "react-dom";

export interface TooltipProps {
  label: ReactNode;
  /** A single focusable element; it receives `aria-describedby`. */
  children: ReactElement<HTMLAttributes<HTMLElement>>;
  /** Preferred side; flips to the other one when there is no room. */
  side?: "top" | "bottom";
}

const HOVER_DELAY_MS = 300;
const VIEWPORT_MARGIN = 8;
const GAP = 6;

interface Coords {
  top: number;
  left: number;
}

function computeCoords(trigger: DOMRect, bubble: DOMRect, side: "top" | "bottom"): Coords {
  const viewportW = window.innerWidth;
  const viewportH = window.innerHeight;
  const fitsTop = trigger.top - GAP - bubble.height >= VIEWPORT_MARGIN;
  const fitsBottom = trigger.bottom + GAP + bubble.height <= viewportH - VIEWPORT_MARGIN;
  const useTop = side === "top" ? fitsTop || !fitsBottom : !fitsBottom && fitsTop;
  const top = useTop ? trigger.top - GAP - bubble.height : trigger.bottom + GAP;

  const centered = trigger.left + trigger.width / 2 - bubble.width / 2;
  const maxLeft = viewportW - VIEWPORT_MARGIN - bubble.width;
  const left = Math.max(VIEWPORT_MARGIN, Math.min(centered, maxLeft));
  return { top, left };
}

/**
 * Shows `label` after a short hover delay and immediately on keyboard focus; Esc hides it.
 * The bubble is portaled to `document.body` so scroll containers and stacking contexts
 * cannot clip or cover it.
 */
export function Tooltip({ label, children, side = "top" }: TooltipProps) {
  const id = useId();
  const [open, setOpen] = useState(false);
  const [coords, setCoords] = useState<Coords | null>(null);
  const anchorRef = useRef<HTMLSpanElement>(null);
  const bubbleRef = useRef<HTMLSpanElement>(null);
  const [pending, setPending] = useState(false);

  const hide = useCallback(() => {
    setPending(false);
    setOpen(false);
    setCoords(null);
  }, []);
  const showNow = () => {
    setPending(false);
    setOpen(true);
  };
  const showSoon = () => {
    setPending(true);
  };

  // Hover delay: the timer lives in an effect so cleanup (leave, focus, unmount) is automatic.
  useEffect(() => {
    if (!pending) return;
    const timer = setTimeout(() => {
      setPending(false);
      setOpen(true);
    }, HOVER_DELAY_MS);
    return () => {
      clearTimeout(timer);
    };
  }, [pending]);

  // Measure the (hidden) bubble, then place it without a visible jump.
  useLayoutEffect(() => {
    if (!open || anchorRef.current === null || bubbleRef.current === null) return;
    setCoords(
      computeCoords(
        anchorRef.current.getBoundingClientRect(),
        bubbleRef.current.getBoundingClientRect(),
        side,
      ),
    );
  }, [open, side, label]);

  useEffect(() => {
    if (!open) return;
    window.addEventListener("scroll", hide, true);
    window.addEventListener("resize", hide);
    return () => {
      window.removeEventListener("scroll", hide, true);
      window.removeEventListener("resize", hide);
    };
  }, [open, hide]);

  const props = children.props;
  const trigger = cloneElement(children, {
    "aria-describedby": open ? id : undefined,
    onMouseEnter: (e) => {
      props.onMouseEnter?.(e);
      showSoon();
    },
    onMouseLeave: (e) => {
      props.onMouseLeave?.(e);
      hide();
    },
    onFocus: (e) => {
      props.onFocus?.(e);
      showNow();
    },
    onBlur: (e) => {
      props.onBlur?.(e);
      hide();
    },
    onKeyDown: (e) => {
      props.onKeyDown?.(e);
      if (e.key === "Escape") hide();
    },
  } satisfies HTMLAttributes<HTMLElement>);

  return (
    <span ref={anchorRef} className="relative inline-flex">
      {trigger}
      {open &&
        createPortal(
          <span
            ref={bubbleRef}
            role="tooltip"
            id={id}
            style={{
              position: "fixed",
              top: coords?.top ?? 0,
              left: coords?.left ?? 0,
              visibility: coords === null ? "hidden" : "visible",
            }}
            className="pointer-events-none z-[1000] w-max max-w-64 rounded-control bg-text px-2 py-1 text-xs text-bg shadow-card"
          >
            {label}
          </span>,
          document.body,
        )}
    </span>
  );
}
