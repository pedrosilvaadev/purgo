import {
  cloneElement,
  useId,
  useState,
  type HTMLAttributes,
  type ReactElement,
  type ReactNode,
} from "react";
import { cx } from "../lib/cx";

export interface TooltipProps {
  label: ReactNode;
  /** A single focusable element; it receives `aria-describedby`. */
  children: ReactElement<HTMLAttributes<HTMLElement>>;
  side?: "top" | "bottom";
}

/** Shows `label` on hover and on keyboard focus; Esc hides it. */
export function Tooltip({ label, children, side = "top" }: TooltipProps) {
  const id = useId();
  const [open, setOpen] = useState(false);
  const show = () => {
    setOpen(true);
  };
  const hide = () => {
    setOpen(false);
  };

  const props = children.props;
  const trigger = cloneElement(children, {
    "aria-describedby": open ? id : undefined,
    onMouseEnter: (e) => {
      props.onMouseEnter?.(e);
      show();
    },
    onMouseLeave: (e) => {
      props.onMouseLeave?.(e);
      hide();
    },
    onFocus: (e) => {
      props.onFocus?.(e);
      show();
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
    <span className="relative inline-flex">
      {trigger}
      {open && (
        <span
          role="tooltip"
          id={id}
          className={cx(
            "pointer-events-none absolute left-1/2 z-50 w-max max-w-64 -translate-x-1/2",
            "rounded-control bg-text px-2 py-1 text-xs text-bg shadow-card",
            side === "top" ? "bottom-full mb-1.5" : "top-full mt-1.5",
          )}
        >
          {label}
        </span>
      )}
    </span>
  );
}
