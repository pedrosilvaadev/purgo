import { useEffect, useId, useRef, type InputHTMLAttributes, type ReactNode } from "react";
import { cx } from "../lib/cx";

export interface CheckboxProps extends Omit<
  InputHTMLAttributes<HTMLInputElement>,
  "type" | "onChange"
> {
  checked: boolean;
  /** Shows the mixed state (some children selected). */
  indeterminate?: boolean;
  onCheckedChange: (checked: boolean) => void;
  label?: ReactNode;
}

export function Checkbox({
  checked,
  indeterminate = false,
  onCheckedChange,
  label,
  className,
  id,
  ...rest
}: CheckboxProps) {
  const ref = useRef<HTMLInputElement>(null);
  const autoId = useId();
  const inputId = id ?? autoId;

  useEffect(() => {
    if (ref.current) ref.current.indeterminate = indeterminate;
  }, [indeterminate]);

  const input = (
    <input
      ref={ref}
      id={inputId}
      type="checkbox"
      checked={checked}
      onChange={(e) => {
        onCheckedChange(e.target.checked);
      }}
      className={cx(
        "size-4 shrink-0 cursor-pointer accent-accent disabled:cursor-not-allowed",
        className,
      )}
      {...rest}
    />
  );

  if (label === undefined) return input;
  return (
    <label htmlFor={inputId} className="inline-flex cursor-pointer items-center gap-2">
      {input}
      <span>{label}</span>
    </label>
  );
}
