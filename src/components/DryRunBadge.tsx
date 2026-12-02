import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { commands, queryKeys } from "../lib/tauri";
import { ShieldIcon } from "./icons";

/** Always visible while simulation mode is on, so nobody mistakes a simulation for a cleanup. */
export function DryRunBadge() {
  const { t } = useTranslation();
  const { data } = useQuery({ queryKey: queryKeys.dryRun, queryFn: () => commands.getDryRun() });
  if (!data?.enabled) return null;
  return (
    <span className="inline-flex items-center gap-1.5 rounded-full bg-warning-soft px-2.5 py-1 text-xs font-semibold text-warning">
      <ShieldIcon size={14} />
      {t("dryRun.badge")}
    </span>
  );
}
