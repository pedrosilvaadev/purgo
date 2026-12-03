import { useTranslation } from "react-i18next";
import { useLocale } from "../i18n";
import type { Destination } from "../lib/bindings";
import { formatSize } from "../lib/format";
import { Button } from "./Button";
import { BroomIcon } from "./icons";

export interface SelectionFooterProps {
  bytes: number;
  count: number;
  destination: Destination;
  onClean: () => void;
  busy?: boolean;
}

/** Sticky footer: "Selected: X GB · Destination: Recycle Bin / Permanent" and the action. */
export function SelectionFooter({
  bytes,
  count,
  destination,
  onClean,
  busy,
}: SelectionFooterProps) {
  const { t } = useTranslation();
  const locale = useLocale();
  return (
    <footer className="sticky bottom-0 flex items-center justify-between gap-4 glass border-t border-line px-6 py-3">
      <p aria-live="polite">
        <span className="text-muted">{t("footer.selected")} </span>
        <span className="font-semibold font-mono tabular-nums">{formatSize(bytes, locale)}</span>
        <span className="text-muted"> ({t("footer.items", { count })})</span>
        <span className="text-muted"> · {t("footer.destination")} </span>
        <span className="font-semibold">{t(`destination.${destination}`)}</span>
      </p>
      <Button
        variant="primary"
        icon={<BroomIcon size={16} />}
        disabled={count === 0 || busy}
        onClick={onClean}
      >
        {t("footer.clean")}
      </Button>
    </footer>
  );
}
