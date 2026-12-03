import { useTranslation } from "react-i18next";
import { SCAN_LEVELS } from "../features/scan/catalog";
import type { ScanLevel } from "../lib/bindings";
import { cx } from "../lib/cx";

/** Segmented control to pick how deep a scan goes, each option with a short description. */
export function ScanLevelPicker({
  value,
  onChange,
}: {
  value: ScanLevel;
  onChange: (level: ScanLevel) => void;
}) {
  const { t } = useTranslation();
  return (
    <div
      role="radiogroup"
      aria-label={t("level.label")}
      className="grid w-full max-w-xl grid-cols-3 gap-2"
    >
      {SCAN_LEVELS.map((level) => (
        <label
          key={level}
          className={cx(
            "flex cursor-pointer flex-col gap-1 rounded-control border px-3 py-2 text-left transition-shadow focus-within:outline-2 focus-within:outline-offset-2 focus-within:outline-focus",
            value === level
              ? "border-accent bg-accent-soft shadow-glow"
              : "glass border-line hover:border-accent",
          )}
        >
          <input
            type="radio"
            name="scan-level"
            value={level}
            checked={value === level}
            onChange={() => {
              onChange(level);
            }}
            className="sr-only"
          />
          <span className="font-semibold">{t(`level.${level}`)}</span>
          <span className="text-[13px] text-muted">{t(`level.${level}Help`)}</span>
        </label>
      ))}
    </div>
  );
}
