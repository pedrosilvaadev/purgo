import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useId } from "react";
import { useTranslation } from "react-i18next";
import { Card, Checkbox } from "../components";
import { useThemeStore, type ThemeMode } from "../features/theme/store";
import { LANGUAGES, useLanguageStore, type LanguagePreference } from "../i18n";
import { commands, queryKeys } from "../lib/tauri";

const THEMES: readonly ThemeMode[] = ["auto", "light", "dark"];

function ThemeSetting() {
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
            }}
            className="size-4 accent-accent"
          />
          {t(`theme.${theme}`)}
        </label>
      ))}
    </fieldset>
  );
}

function LanguageSetting() {
  const { t } = useTranslation();
  const id = useId();
  const preference = useLanguageStore((s) => s.preference);
  const setPreference = useLanguageStore((s) => s.setPreference);
  const options: readonly LanguagePreference[] = ["auto", ...LANGUAGES];
  return (
    <div className="flex flex-col gap-2">
      <label htmlFor={id} className="font-semibold">
        {t("language.label")}
      </label>
      <select
        id={id}
        value={preference}
        onChange={(e) => {
          setPreference(e.target.value as LanguagePreference);
        }}
        className="h-9 w-72 rounded-control border border-line bg-surface px-2"
      >
        {options.map((option) => (
          <option key={option} value={option}>
            {t(`language.${option}`)}
          </option>
        ))}
      </select>
    </div>
  );
}

function DryRunSetting() {
  const { t } = useTranslation();
  const client = useQueryClient();
  const { data } = useQuery({ queryKey: queryKeys.dryRun, queryFn: () => commands.getDryRun() });
  const mutation = useMutation({
    mutationFn: (enabled: boolean) => commands.setDryRun(enabled),
    onSuccess: (state) => {
      client.setQueryData(queryKeys.dryRun, state);
    },
  });

  return (
    <div className="flex flex-col gap-1">
      <Checkbox
        checked={data?.enabled ?? false}
        disabled={data === undefined || data.forcedByCli || mutation.isPending}
        onCheckedChange={(enabled) => {
          mutation.mutate(enabled);
        }}
        label={<span className="font-semibold">{t("dryRun.setting")}</span>}
      />
      <p className="pl-6 text-muted">
        {data?.forcedByCli ? t("dryRun.forced") : t("dryRun.description")}
      </p>
    </div>
  );
}

export function Settings() {
  const { t } = useTranslation();
  return (
    <div className="mx-auto flex max-w-2xl flex-col gap-4 p-6">
      <Card title={t("settings.appearance")}>
        <div className="flex flex-col gap-6">
          <ThemeSetting />
          <LanguageSetting />
        </div>
      </Card>
      <Card title={t("settings.cleaning")}>
        <DryRunSetting />
      </Card>
    </div>
  );
}
