import type { ReactNode } from "react";
import {
  AppsIcon,
  CodeIcon,
  CopyIcon,
  FileIcon,
  GlobeIcon,
  PackageIcon,
  PieIcon,
  PowerIcon,
  SettingsIcon,
  SparkleIcon,
  TrashIcon,
  WindowsIcon,
} from "../../components/icons";

export type ChannelId =
  | "smartScan"
  | "system"
  | "dev"
  | "apps"
  | "browsers"
  | "largeFiles"
  | "nodeModules"
  | "duplicates"
  | "spaceLens"
  | "startup"
  | "recycleBin"
  | "settings";

export interface Channel {
  id: ChannelId;
  /** Ctrl+number shortcut (PLAN.md section 6). */
  number?: number;
  icon: ReactNode;
}

/** Numbered channels, in sidebar order. */
export const MAIN_CHANNELS: readonly Channel[] = [
  { id: "smartScan", number: 0, icon: <SparkleIcon /> },
  { id: "system", number: 1, icon: <WindowsIcon /> },
  { id: "dev", number: 2, icon: <CodeIcon /> },
  { id: "apps", number: 3, icon: <AppsIcon /> },
  { id: "browsers", number: 4, icon: <GlobeIcon /> },
  { id: "largeFiles", number: 5, icon: <FileIcon /> },
  { id: "nodeModules", number: 6, icon: <PackageIcon /> },
  { id: "duplicates", number: 7, icon: <CopyIcon /> },
  { id: "spaceLens", number: 8, icon: <PieIcon /> },
  { id: "startup", number: 9, icon: <PowerIcon /> },
];

/** Shown at the bottom of the sidebar. */
export const FOOTER_CHANNELS: readonly Channel[] = [
  { id: "recycleBin", icon: <TrashIcon /> },
  { id: "settings", icon: <SettingsIcon /> },
];

export function channelForNumber(n: number): ChannelId | undefined {
  return MAIN_CHANNELS.find((c) => c.number === n)?.id;
}
