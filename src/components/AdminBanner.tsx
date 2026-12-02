import { useMutation, useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { commands, errorKind, queryKeys } from "../lib/tauri";
import { Button } from "./Button";
import { ShieldIcon } from "./icons";

/**
 * Shown above a list with admin-only categories while the app is not elevated. The button
 * relaunches LimpaWin as administrator (UAC prompt); see ADR 0004.
 */
export function AdminBanner() {
  const { t } = useTranslation();
  const elevated = useQuery({ queryKey: queryKeys.elevated, queryFn: () => commands.isElevated() });
  const relaunch = useMutation({ mutationFn: () => commands.relaunchAsAdmin() });

  if (elevated.data !== false) return null;
  const failed = relaunch.isError && errorKind(relaunch.error) !== "cancelled";

  return (
    <div className="flex items-center gap-3 border-b border-line bg-surface-2 px-6 py-2.5">
      <ShieldIcon size={18} className="shrink-0 text-muted" />
      <p className="flex-1 text-[13px]">
        {t("admin.notice")}
        {failed && <span className="block text-danger">{t("admin.failed")}</span>}
      </p>
      <Button
        size="sm"
        disabled={relaunch.isPending}
        onClick={() => {
          relaunch.mutate();
        }}
      >
        {t("admin.relaunch")}
      </Button>
    </div>
  );
}
