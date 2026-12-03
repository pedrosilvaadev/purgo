import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import { useLanguageStore } from "../../i18n";
import type { Settings_Serialize } from "../../lib/bindings";
import { commands, queryKeys } from "../../lib/tauri";
import { useDuplicatesStore } from "../duplicates/store";
import { useLargeFilesStore } from "../largeFiles/store";
import { useNodeModulesStore } from "../nodeModules/store";
import { useScanStore } from "../scan/store";
import { useThemeStore } from "../theme/store";

export type Settings = Settings_Serialize;

export function useSettings() {
  return useQuery({ queryKey: queryKeys.settings, queryFn: () => commands.getSettings() });
}

/**
 * Saves a change to the settings file. The backend checks the values and answers with what it
 * kept; simulation mode may change with it, so its query is refreshed too.
 */
export function useSaveSettings() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: async (change: Partial<Settings> | "reset") => {
      if (change === "reset") return commands.resetSettings();
      const current =
        client.getQueryData<Settings>(queryKeys.settings) ?? (await commands.getSettings());
      return commands.updateSettings({ ...current, ...change });
    },
    onSuccess: (settings) => {
      client.setQueryData(queryKeys.settings, settings);
      void client.invalidateQueries({ queryKey: queryKeys.dryRun });
    },
  });
}

/**
 * Pushes the saved settings into the stores that use them: theme and language (which also keep a
 * localStorage copy, so the first paint already has the right theme), and the scan defaults.
 */
export function useSettingsSync() {
  const { data } = useSettings();
  useEffect(() => {
    if (data === undefined) return;
    useThemeStore.getState().setMode(data.theme);
    useLanguageStore.getState().setPreference(data.language);
    useLargeFilesStore.getState().setMinMb(data.largeFilesMinMb);
    useNodeModulesStore.getState().setMinAgeDays(data.nodeModulesDays);
    useDuplicatesStore.getState().setExtraFolders(data.duplicateFolders);
  }, [data]);

  // Only when the saved level changes, so an unrelated save does not undo the level picked in
  // the Smart Scan hero.
  const scanLevel = data?.scanLevel;
  useEffect(() => {
    if (scanLevel !== undefined) useScanStore.getState().setLevel(scanLevel);
  }, [scanLevel]);
}
