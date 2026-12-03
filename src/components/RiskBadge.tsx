import { useTranslation } from "react-i18next";
import type { Risk } from "../lib/bindings";
import { cx } from "../lib/cx";
import { InfoIcon, ShieldIcon, WarningIcon } from "./icons";

const STYLES: Record<Risk, { icon: typeof ShieldIcon; className: string }> = {
  safe: { icon: ShieldIcon, className: "bg-accent-soft text-accent" },
  caution: { icon: InfoIcon, className: "bg-warning-soft text-warning" },
  advanced: { icon: WarningIcon, className: "bg-danger-soft text-danger" },
};

/** Risk level of a category: icon, text and color together, so color is never the only cue. */
export function RiskBadge({ risk, className }: { risk: Risk; className?: string }) {
  const { t } = useTranslation();
  const { icon: Icon, className: tone } = STYLES[risk];
  return (
    <span
      data-risk={risk}
      className={cx(
        "inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-xs font-medium",
        tone,
        className,
      )}
    >
      <Icon size={12} />
      {t(`risk.${risk}`)}
    </span>
  );
}
