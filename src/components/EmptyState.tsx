import type { ReactNode } from "react";
import { cx } from "../lib/cx";

export interface EmptyStateProps {
  icon?: ReactNode;
  title: ReactNode;
  description?: ReactNode;
  action?: ReactNode;
  className?: string;
}

export function EmptyState({ icon, title, description, action, className }: EmptyStateProps) {
  return (
    <div
      className={cx(
        "flex flex-col items-center justify-center gap-2 px-6 py-12 text-center",
        className,
      )}
    >
      {icon !== undefined && <div className="mb-1 text-muted">{icon}</div>}
      <p className="text-[15px] font-semibold">{title}</p>
      {description !== undefined && <p className="max-w-md text-muted">{description}</p>}
      {action !== undefined && <div className="mt-3">{action}</div>}
    </div>
  );
}
