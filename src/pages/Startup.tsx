import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { useTranslation } from "react-i18next";
import { Button, EmptyState } from "../components";
import { AdminBanner } from "../components/AdminBanner";
import { PowerIcon, WarningIcon } from "../components/icons";
import type { StartupItem, StartupSource } from "../lib/bindings";
import { cx } from "../lib/cx";
import { commands, queryKeys } from "../lib/tauri";

const SOURCES: StartupSource[] = [
  "runUser",
  "folderUser",
  "runMachine",
  "runMachine32",
  "folderCommon",
  "task",
];

/** An on/off switch: a checkbox for assistive technology, drawn as a track and thumb. */
function Switch({
  checked,
  disabled,
  label,
  onChange,
}: {
  checked: boolean;
  disabled: boolean;
  label: string;
  onChange: (next: boolean) => void;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={() => {
        onChange(!checked);
      }}
      className={cx(
        "relative h-5 w-9 shrink-0 rounded-full transition-colors disabled:cursor-not-allowed disabled:opacity-50",
        checked ? "bg-accent" : "bg-muted",
      )}
    >
      <span
        aria-hidden="true"
        className={cx(
          "absolute top-0.5 size-4 rounded-full bg-surface shadow transition-[left]",
          checked ? "left-[18px]" : "left-0.5",
        )}
      />
    </button>
  );
}

function Row({
  item,
  busy,
  onToggle,
}: {
  item: StartupItem;
  busy: boolean;
  onToggle: (item: StartupItem, enabled: boolean) => void;
}) {
  const { t } = useTranslation();
  const isFile = item.source === "folderUser" || item.source === "folderCommon";
  return (
    <li className="flex items-center gap-3 px-4 py-2.5 hover:bg-surface-2">
      <Switch
        checked={item.enabled}
        disabled={!item.canToggle || busy}
        label={t("startup.toggle", { name: item.name })}
        onChange={(next) => {
          onToggle(item, next);
        }}
      />
      <div className="min-w-0 flex-1">
        <p className="flex flex-wrap items-center gap-2">
          <span className="truncate font-medium">{item.name}</span>
          {item.orphan && (
            <span className="rounded-full bg-warning-soft px-2 py-0.5 text-xs text-warning">
              {t("startup.orphan")}
            </span>
          )}
          {!item.canToggle && (
            <span className="rounded-full bg-surface-2 px-2 py-0.5 text-xs text-muted">
              {t(item.source === "task" ? "startup.taskReadOnly" : "startup.needsAdmin")}
            </span>
          )}
        </p>
        <p className="truncate text-[13px] text-muted" title={item.command}>
          {item.command}
        </p>
      </div>
      <span className="w-20 text-right text-[13px] text-muted">
        {t(item.enabled ? "startup.on" : "startup.off")}
      </span>
      {isFile && (
        <Button size="sm" onClick={() => void revealItemInDir(item.command)}>
          {t("list.showInExplorer")}
        </Button>
      )}
    </li>
  );
}

/** Channel 9: what starts with Windows, with a reversible on/off switch (ADR 0005). */
export function Startup() {
  const { t } = useTranslation();
  const client = useQueryClient();
  const list = useQuery({
    queryKey: queryKeys.startup,
    queryFn: () => commands.listStartupItems(),
  });
  const toggle = useMutation({
    mutationFn: ({ id, enabled }: { id: string; enabled: boolean }) =>
      commands.setStartupEnabled(id, enabled),
    onSuccess: (result) => {
      client.setQueryData(queryKeys.startup, result.items);
    },
  });

  if (list.isError) {
    return (
      <EmptyState
        icon={<WarningIcon size={28} />}
        title={t("error.internal")}
        action={<Button onClick={() => void list.refetch()}>{t("error.retry")}</Button>}
      />
    );
  }
  if (list.data === undefined) {
    return (
      <p role="status" className="p-12 text-center text-muted">
        {t("startup.loading")}
      </p>
    );
  }
  const items = list.data;
  if (items.length === 0) {
    return (
      <EmptyState
        icon={<PowerIcon size={28} />}
        title={t("startup.emptyTitle")}
        description={t("startup.emptyDescription")}
      />
    );
  }

  const needsAdmin = items.some((i) => !i.canToggle && i.source !== "task");
  const enabled = items.filter((i) => i.enabled).length;
  return (
    <div className="flex h-full flex-col">
      {needsAdmin && <AdminBanner />}
      <div className="flex flex-wrap items-center gap-3 border-b border-line px-6 py-3">
        <p className="flex-1 text-muted">
          {t("startup.summary", { count: items.length, enabled })}
        </p>
        <Button onClick={() => void list.refetch()} disabled={list.isFetching}>
          {t("common.refresh")}
        </Button>
      </div>
      <div aria-live="polite" className="px-6">
        {toggle.data?.simulated === true && (
          <p className="mt-3 rounded-control bg-accent-soft px-3 py-2 text-[13px]">
            {t("startup.simulated")}
          </p>
        )}
        {toggle.isError && (
          <p className="mt-3 rounded-control bg-danger-soft px-3 py-2 text-[13px] text-danger">
            {t("startup.failed")}
          </p>
        )}
      </div>
      <div className="min-h-0 flex-1 overflow-auto px-6 py-4">
        {SOURCES.map((source) => {
          const group = items.filter((i) => i.source === source);
          if (group.length === 0) return null;
          return (
            <section key={source} className="mb-4">
              <h2 className="mb-1 text-[13px] font-semibold text-muted">
                {t(`startup.source.${source}`)}
              </h2>
              <ul
                aria-label={t(`startup.source.${source}`)}
                className="glass rounded-card border border-line"
              >
                {group.map((item) => (
                  <Row
                    key={item.id}
                    item={item}
                    busy={toggle.isPending}
                    onToggle={(it, next) => {
                      toggle.mutate({ id: it.id, enabled: next });
                    }}
                  />
                ))}
              </ul>
            </section>
          );
        })}
        <p className="text-[13px] text-muted">{t("startup.note")}</p>
      </div>
    </div>
  );
}
