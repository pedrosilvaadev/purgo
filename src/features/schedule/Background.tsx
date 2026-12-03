import { defaultWindowIcon } from "@tauri-apps/api/app";
import { Menu } from "@tauri-apps/api/menu";
import { TrayIcon } from "@tauri-apps/api/tray";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  isPermissionGranted,
  requestPermission,
  sendNotification,
} from "@tauri-apps/plugin-notification";
import type { TFunction } from "i18next";
import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { useLocale } from "../../i18n";
import { formatSize } from "../../lib/format";
import { commands } from "../../lib/tauri";
import { useCleanStore } from "../clean/store";
import { useNavigation } from "../navigation/store";
import { useScanStore } from "../scan/store";
import { useSettings } from "../settings/hooks";
import { useUpdateStore } from "../updates/store";
import {
  CHECK_EVERY_MS,
  isDue,
  runScheduledScan,
  useScheduleStore,
  type ScheduledOutcome,
} from "./schedule";

const TRAY_ID = "main";
/** Below this, a scheduled scan stays quiet: not worth interrupting anyone. */
export const NOTIFY_MIN_BYTES = 100 * 1024 * 1024;

async function showWindow() {
  const win = getCurrentWindow();
  await win.show();
  await win.unminimize();
  await win.setFocus();
}

async function notify(title: string, body: string) {
  let granted = await isPermissionGranted();
  if (!granted) granted = (await requestPermission()) === "granted";
  if (granted) sendNotification({ title, body });
}

/** The notification for a scheduled run, or `null` when there is nothing worth saying. */
export function notificationFor(
  outcome: ScheduledOutcome,
  t: TFunction,
  locale: string,
): { title: string; body: string } | null {
  if (outcome.kind === "cleaned") {
    const size = formatSize(outcome.report.freedBytes, locale);
    return {
      title: t(outcome.report.dryRun ? "schedule.cleanedDryRun" : "schedule.cleaned", { size }),
      body: t("schedule.cleanedBody"),
    };
  }
  if (outcome.bytes < NOTIFY_MIN_BYTES) return null;
  return {
    title: t("schedule.found", { size: formatSize(outcome.bytes, locale) }),
    body: t("schedule.foundBody"),
  };
}

/** Tray icon with Open, Scan now and Quit; labels follow the language. */
function useTray() {
  const { t } = useTranslation();
  useEffect(() => {
    void (async () => {
      const menu = await Menu.new({
        items: [
          { id: "open", text: t("tray.open"), action: () => void showWindow() },
          {
            id: "scan",
            text: t("tray.scan"),
            action: () => {
              void showWindow();
              useNavigation.getState().go("smartScan");
              void useScanStore.getState().startScan();
            },
          },
          { item: "Separator" },
          { id: "quit", text: t("tray.quit"), action: () => void commands.quitApp() },
        ],
      });
      const existing = await TrayIcon.getById(TRAY_ID);
      if (existing) {
        await existing.setMenu(menu);
        return;
      }
      const icon = await defaultWindowIcon();
      await TrayIcon.new({
        id: TRAY_ID,
        ...(icon === null ? {} : { icon }),
        tooltip: "LimpaWin",
        menu,
        showMenuOnLeftClick: false,
        action: (event) => {
          if (event.type === "Click" && event.button === "Left" && event.buttonState === "Up") {
            void showWindow();
          }
        },
      });
    })().catch(() => {
      // No tray (for example in a browser preview): the app works without it.
    });
  }, [t]);
}

/**
 * Runs the scheduled scan while LimpaWin is open, and closes the window to the tray while a
 * schedule is on, so the scan can still run (ADR 0006).
 */
function useScheduler() {
  const { t } = useTranslation();
  const locale = useLocale();
  const { data: settings } = useSettings();
  const running = useRef(false);
  const schedule = settings?.scheduledScan ?? "off";
  const autoClean = settings?.autoClean ?? false;

  useEffect(() => {
    const store = useScheduleStore.getState();
    if (schedule === "off") {
      store.setLastRun(null);
      return;
    }
    if (store.lastRunMs === null) store.setLastRun(Date.now());

    const check = () => {
      const busy =
        running.current ||
        useScanStore.getState().status === "scanning" ||
        useCleanStore.getState().phase !== "idle";
      if (busy || !isDue(schedule, useScheduleStore.getState().lastRunMs, Date.now())) return;
      running.current = true;
      runScheduledScan(autoClean)
        .then((outcome) => {
          useScheduleStore.getState().setLastRun(Date.now());
          const message = notificationFor(outcome, t, locale);
          if (message) void notify(message.title, message.body).catch(() => undefined);
        })
        .catch(() => {
          // Busy or failed: try again at the next check.
        })
        .finally(() => {
          running.current = false;
        });
    };
    check();
    const id = setInterval(check, CHECK_EVERY_MS);
    return () => {
      clearInterval(id);
    };
  }, [schedule, autoClean, t, locale]);

  useEffect(() => {
    if (schedule === "off") return;
    const win = getCurrentWindow();
    const unlisten = win
      .onCloseRequested((event) => {
        event.preventDefault();
        void win.hide();
      })
      .catch(() => undefined);
    return () => {
      void unlisten.then((stop) => stop?.());
    };
  }, [schedule]);
}

/** Looks for a new version once per launch, unless turned off in the settings. */
function useUpdateCheck() {
  const { data: settings } = useSettings();
  const checked = useRef(false);
  useEffect(() => {
    if (settings === undefined || !settings.checkUpdates || checked.current) return;
    checked.current = true;
    void useUpdateStore.getState().check();
  }, [settings]);
}

/** Work that runs with the app rather than with a screen: tray, scheduled scans, updates. */
export function Background() {
  useTray();
  useScheduler();
  useUpdateCheck();
  return null;
}
