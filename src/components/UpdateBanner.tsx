import { useTranslation } from "react-i18next";
import { useCleanStore } from "../features/clean/store";
import { useUpdateStore } from "../features/updates/store";
import { Button } from "./Button";

/** Shown above the screens when a newer LimpaWin is out. */
export function UpdateBanner() {
  const { t } = useTranslation();
  const { status, version, dismissed, install, dismiss } = useUpdateStore();
  const cleaning = useCleanStore((s) => s.phase !== "idle");
  if (dismissed || (status !== "available" && status !== "installing") || version === null) {
    return null;
  }
  const installing = status === "installing";
  return (
    <div
      role="status"
      className="flex flex-wrap items-center gap-3 border-b border-line bg-accent-soft px-6 py-2.5"
    >
      <p className="flex-1 text-[13px]">
        {installing ? t("update.installing", { version }) : t("update.available", { version })}
      </p>
      {!installing && (
        <>
          <Button size="sm" variant="primary" disabled={cleaning} onClick={() => void install()}>
            {t("update.install")}
          </Button>
          <Button size="sm" onClick={dismiss}>
            {t("update.later")}
          </Button>
        </>
      )}
    </div>
  );
}
