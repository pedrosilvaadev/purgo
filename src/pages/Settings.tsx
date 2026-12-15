import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button, Card, Checkbox } from "../components";
import { FolderIcon } from "../components/icons";
import { SCAN_LEVELS } from "../features/scan/catalog";
import { MIN_SIZES_MB } from "../features/largeFiles/store";
import { AGES_DAYS } from "../features/nodeModules/store";
import {
  useSaveSettings,
  useSettings,
  type Settings as SettingsData,
} from "../features/settings/hooks";
import { useThemeStore, type ThemeMode } from "../features/theme/store";
import { useUpdateStore } from "../features/updates/store";
import { LANGUAGES, useLanguageStore, useLocale, type LanguagePreference } from "../i18n";
import { formatSize } from "../lib/format";
import type { ScanSchedule } from "../lib/bindings";
import { commands, queryKeys } from "../lib/tauri";

const THEMES: readonly ThemeMode[] = ["auto", "light", "dark"];
const SCHEDULES: readonly ScanSchedule[] = ["off", "weekly", "monthly"];
const MB = 1024 * 1024;

type Save = (change: Partial<SettingsData>) => void;

function ThemeSetting({ save }: { save: Save }) {
  const { t } = useTranslation();
  const mode = useThemeStore((s) => s.mode);
  const setMode = useThemeStore((s) => s.setMode);
  return (
    <fieldset className="flex flex-col gap-2">
      <legend className="mb-2 font-semibold">{t("theme.label")}</legend>
      {THEMES.map((theme) => (
        <label key={theme} className="inline-flex cursor-pointer items-center gap-2">
          <input
            type="radio"
            name="theme"
            value={theme}
            checked={mode === theme}
            onChange={() => {
              setMode(theme);
              save({ theme });
            }}
            className="size-4 accent-accent"
          />
          {t(`theme.${theme}`)}
        </label>
      ))}
    </fieldset>
  );
}

function Select<T extends string | number>({
  label,
  description,
  value,
  options,
  format,
  onChange,
}: {
  label: string;
  description?: string;
  value: T;
  options: readonly T[];
  format: (option: T) => string;
  onChange: (value: T) => void;
}) {
  const id = useId();
  const descriptionId = useId();
  return (
    <div className="flex flex-col gap-2">
      <label htmlFor={id} className="font-semibold">
        {label}
      </label>
      <select
        id={id}
        aria-describedby={description === undefined ? undefined : descriptionId}
        value={value}
        onChange={(e) => {
          const picked = options.find((o) => String(o) === e.target.value);
          if (picked !== undefined) onChange(picked);
        }}
        className="h-9 w-72 rounded-control border border-control bg-surface px-2"
      >
        {options.map((option) => (
          <option key={option} value={option}>
            {format(option)}
          </option>
        ))}
      </select>
      {description !== undefined && (
        <p id={descriptionId} className="text-muted">
          {description}
        </p>
      )}
    </div>
  );
}

function LanguageSetting({ save }: { save: Save }) {
  const { t } = useTranslation();
  const preference = useLanguageStore((s) => s.preference);
  const setPreference = useLanguageStore((s) => s.setPreference);
  const options: readonly LanguagePreference[] = ["auto", ...LANGUAGES];
  return (
    <Select
      label={t("language.label")}
      value={preference}
      options={options}
      format={(o) => t(`language.${o}`)}
      onChange={(language) => {
        setPreference(language);
        save({ language });
      }}
    />
  );
}

function DryRunSetting() {
  const { t } = useTranslation();
  const descriptionId = useId();
  const client = useQueryClient();
  const { data } = useQuery({ queryKey: queryKeys.dryRun, queryFn: () => commands.getDryRun() });
  const mutation = useMutation({
    mutationFn: (enabled: boolean) => commands.setDryRun(enabled),
    onSuccess: (state) => {
      client.setQueryData(queryKeys.dryRun, state);
      void client.invalidateQueries({ queryKey: queryKeys.settings });
    },
  });

  return (
    <div className="flex flex-col gap-1">
      <Checkbox
        checked={data?.enabled ?? false}
        disabled={data === undefined || data.forcedByCli || mutation.isPending}
        aria-describedby={descriptionId}
        onCheckedChange={(enabled) => {
          mutation.mutate(enabled);
        }}
        label={<span className="font-semibold">{t("dryRun.setting")}</span>}
      />
      <p id={descriptionId} className="pl-6 text-muted">
        {data?.forcedByCli ? t("dryRun.forced") : t("dryRun.description")}
      </p>
    </div>
  );
}

function Toggle({
  checked,
  label,
  description,
  onChange,
}: {
  checked: boolean;
  label: string;
  description: string;
  onChange: (checked: boolean) => void;
}) {
  const descriptionId = useId();
  return (
    <div className="flex flex-col gap-1">
      <Checkbox
        checked={checked}
        aria-describedby={descriptionId}
        onCheckedChange={onChange}
        label={<span className="font-semibold">{label}</span>}
      />
      <p id={descriptionId} className="pl-6 text-muted">
        {description}
      </p>
    </div>
  );
}

function AutoClean({
  checked,
  disabled,
  save,
}: {
  checked: boolean;
  disabled: boolean;
  save: Save;
}) {
  const { t } = useTranslation();
  const descriptionId = useId();
  return (
    <div className="flex flex-col gap-1">
      <Checkbox
        checked={checked}
        disabled={disabled}
        aria-describedby={descriptionId}
        onCheckedChange={(autoClean) => {
          save({ autoClean });
        }}
        label={<span className="font-semibold">{t("schedule.autoClean")}</span>}
      />
      <p id={descriptionId} className="pl-6 text-muted">
        {t("schedule.autoCleanHelp")}
      </p>
    </div>
  );
}

function DuplicateFolders({ folders, save }: { folders: string[]; save: Save }) {
  const { t } = useTranslation();
  const helpId = useId();
  return (
    <div className="flex flex-col gap-2">
      <p className="font-semibold">{t("settings.duplicateFolders")}</p>
      <p id={helpId} className="text-muted">
        {t("settings.duplicateFoldersHelp")}
      </p>
      {folders.length > 0 && (
        <ul
          aria-label={t("settings.duplicateFolders")}
          aria-describedby={helpId}
          className="flex flex-col gap-1"
        >
          {folders.map((folder) => (
            <li key={folder} className="flex items-center gap-2">
              <FolderIcon size={16} className="shrink-0 text-muted" />
              <span className="min-w-0 flex-1 truncate">{folder}</span>
              <Button
                size="sm"
                aria-label={t("settings.removeFolder", { folder })}
                onClick={() => {
                  save({ duplicateFolders: folders.filter((f) => f !== folder) });
                }}
              >
                {t("settings.remove")}
              </Button>
            </li>
          ))}
        </ul>
      )}
      <div>
        <Button
          size="sm"
          onClick={() => {
            void open({ directory: true, multiple: false }).then((picked) => {
              if (typeof picked === "string") save({ duplicateFolders: [...folders, picked] });
            });
          }}
        >
          {t("settings.addFolder")}
        </Button>
      </div>
    </div>
  );
}

function CheckNow() {
  const { t } = useTranslation();
  const { status, version, check } = useUpdateStore();
  const message =
    status === "checking"
      ? t("update.checking")
      : status === "none"
        ? t("update.none")
        : status === "error"
          ? t("update.error")
          : status === "available" && version !== null
            ? t("update.available", { version })
            : null;
  return (
    <div className="flex flex-wrap items-center gap-3 pl-6">
      <Button
        size="sm"
        disabled={status === "checking" || status === "installing"}
        onClick={() => void check()}
      >
        {t("update.checkNow")}
      </Button>
      {message !== null && (
        <span aria-live="polite" className="text-[13px] text-muted">
          {message}
        </span>
      )}
    </div>
  );
}

function Reset({ onReset, busy }: { onReset: () => void; busy: boolean }) {
  const { t } = useTranslation();
  const [asking, setAsking] = useState(false);
  const resetButton = useRef<HTMLButtonElement>(null);
  const cancelButton = useRef<HTMLButtonElement>(null);
  const wasAsking = useRef(false);

  // The button that was pressed disappears: move focus to the safe choice, and back afterwards.
  useEffect(() => {
    if (asking) cancelButton.current?.focus();
    else if (wasAsking.current) resetButton.current?.focus();
    wasAsking.current = asking;
  }, [asking]);

  if (!asking) {
    return (
      <Button
        ref={resetButton}
        onClick={() => {
          setAsking(true);
        }}
      >
        {t("settings.reset")}
      </Button>
    );
  }
  return (
    <div
      className="flex flex-wrap items-center gap-3"
      role="group"
      aria-label={t("settings.reset")}
    >
      <p>{t("settings.resetConfirm")}</p>
      <Button
        variant="danger"
        disabled={busy}
        onClick={() => {
          onReset();
          setAsking(false);
        }}
      >
        {t("settings.resetYes")}
      </Button>
      <Button
        ref={cancelButton}
        onClick={() => {
          setAsking(false);
        }}
      >
        {t("common.cancel")}
      </Button>
    </div>
  );
}

export function Settings() {
  const { t } = useTranslation();
  const locale = useLocale();
  const settings = useSettings();
  const mutation = useSaveSettings();
  const save: Save = (change) => {
    mutation.mutate(change);
  };
  const data = settings.data;

  return (
    <div className="mx-auto flex max-w-2xl flex-col gap-4 p-6">
      {mutation.isError && (
        <p role="alert" className="rounded-control bg-danger-soft px-3 py-2 text-danger">
          {t("settings.saveFailed")}
        </p>
      )}
      <Card title={t("settings.appearance")}>
        <div className="flex flex-col gap-6">
          <ThemeSetting save={save} />
          <LanguageSetting save={save} />
        </div>
      </Card>
      <Card title={t("settings.cleaning")}>
        <div className="flex flex-col gap-6">
          <DryRunSetting />
          {data !== undefined && (
            <Toggle
              checked={data.verboseLog}
              label={t("settings.verboseLog")}
              description={t("settings.verboseLogHelp")}
              onChange={(verboseLog) => {
                save({ verboseLog });
              }}
            />
          )}
        </div>
      </Card>
      {data !== undefined && (
        <>
          <Card title={t("settings.tools")}>
            <div className="flex flex-col gap-6">
              <Select
                label={t("settings.largeFilesMin")}
                value={data.largeFilesMinMb}
                options={MIN_SIZES_MB}
                format={(mb) => formatSize(mb * MB, locale)}
                onChange={(largeFilesMinMb) => {
                  save({ largeFilesMinMb });
                }}
              />
              <Select
                label={t("settings.nodeModulesDays")}
                value={data.nodeModulesDays}
                options={AGES_DAYS}
                format={(days) => t("nodeModules.days", { count: days })}
                onChange={(nodeModulesDays) => {
                  save({ nodeModulesDays });
                }}
              />
              <DuplicateFolders folders={data.duplicateFolders} save={save} />
              <Select
                label={t("level.setting")}
                description={t("level.settingHelp")}
                value={data.scanLevel}
                options={SCAN_LEVELS}
                format={(level) => t(`level.${level}`)}
                onChange={(scanLevel) => {
                  save({ scanLevel });
                }}
              />
            </div>
          </Card>
          <Card title={t("schedule.label")}>
            <div className="flex flex-col gap-6">
              <Select
                label={t("schedule.label")}
                description={t("schedule.help")}
                value={data.scheduledScan}
                options={SCHEDULES}
                format={(s) => t(`schedule.${s}`)}
                onChange={(scheduledScan) => {
                  save({ scheduledScan });
                }}
              />
              <AutoClean
                checked={data.autoClean}
                disabled={data.scheduledScan === "off"}
                save={save}
              />
            </div>
          </Card>
          <Card title={t("settings.app")}>
            <div className="flex flex-col gap-6">
              <Toggle
                checked={data.checkUpdates}
                label={t("settings.checkUpdates")}
                description={t("settings.checkUpdatesHelp")}
                onChange={(checkUpdates) => {
                  save({ checkUpdates });
                }}
              />
              <CheckNow />
              <Reset
                busy={mutation.isPending}
                onReset={() => {
                  mutation.mutate("reset");
                }}
              />
            </div>
          </Card>
        </>
      )}
    </div>
  );
}
