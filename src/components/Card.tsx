import type { HTMLAttributes, ReactNode } from "react";
import { cx } from "../lib/cx";

export interface CardProps extends Omit<HTMLAttributes<HTMLElement>, "title"> {
  title?: ReactNode;
  actions?: ReactNode;
}

export function Card({ title, actions, className, children, ...rest }: CardProps) {
  return (
    <section
      className={cx("rounded-card border border-line bg-surface p-4 shadow-card", className)}
      {...rest}
    >
      {(title !== undefined || actions !== undefined) && (
        <header className="mb-3 flex items-center justify-between gap-3">
          {title !== undefined && <h2 className="text-[15px] font-semibold">{title}</h2>}
          {actions}
        </header>
      )}
      {children}
    </section>
  );
}
