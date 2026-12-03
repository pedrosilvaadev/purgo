import { QueryClientProvider } from "@tanstack/react-query";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { render, type RenderResult } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach } from "vitest";
import { createQueryClient } from "../app/providers";
import { useDuplicatesStore } from "../features/duplicates/store";
import { useLargeFilesStore } from "../features/largeFiles/store";
import { useNodeModulesStore } from "../features/nodeModules/store";
import { useScanStore } from "../features/scan/store";
import { useThemeStore } from "../features/theme/store";
import { useLanguageStore } from "../i18n";

type Handler = (args: Record<string, unknown>) => unknown;

/**
 * Fakes the Tauri backend: `handlers` maps command names (`get_disk_usage`) to results. A
 * handler that throws rejects like a failed command. Unknown commands fail the test loudly.
 * Events are mocked too, so `emit` from `@tauri-apps/api/event` reaches `listen` callbacks.
 */
export function mockBackend(handlers: Record<string, Handler>): void {
  mockIPC(
    (cmd, payload) => {
      const handler = handlers[cmd] ?? (cmd === "get_settings" ? currentSettings : undefined);
      if (handler === undefined) throw new Error(`unexpected command ${cmd}`);
      return handler((payload ?? {}) as Record<string, unknown>);
    },
    { shouldMockEvents: true },
  );
}

/**
 * Default `get_settings`: whatever the stores already hold, so the settings sync in `Shell` keeps
 * the language, theme and scan defaults a test set up.
 */
function currentSettings(): unknown {
  return {
    language: useLanguageStore.getState().preference,
    theme: useThemeStore.getState().mode,
    largeFilesMinMb: useLargeFilesStore.getState().minMb,
    nodeModulesDays: useNodeModulesStore.getState().minAgeDays,
    duplicateFolders: useDuplicatesStore.getState().extraFolders,
    dryRun: false,
    verboseLog: false,
    checkUpdates: true,
    scheduledScan: "off",
    autoClean: false,
    scanLevel: useScanStore.getState().level,
  };
}

afterEach(() => {
  clearMocks();
});

export function renderWithProviders(ui: ReactElement): RenderResult {
  return render(<QueryClientProvider client={createQueryClient()}>{ui}</QueryClientProvider>);
}

export const GB = 1024 ** 3;

/** Makes a mocked command fail like the backend: with a plain `CommandError` object. */
export function commandError(kind: string, message = ""): Promise<never> {
  // eslint-disable-next-line @typescript-eslint/prefer-promise-reject-errors
  return Promise.reject({ kind, message });
}
