import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  CLEAN_PROGRESS_EVENT,
  DUPLICATES_PROGRESS_EVENT,
  LARGE_FILES_PROGRESS_EVENT,
  NODE_MODULES_PROGRESS_EVENT,
  SCAN_DONE_EVENT,
  SCAN_PROGRESS_EVENT,
  commands,
  type CleanProgress_Serialize,
  type CommandError,
  type DuplicatesProgress,
  type LargeFilesProgress,
  type NodeModulesProgress,
  type ScanDone,
  type ScanProgress,
} from "./bindings";

export { commands };
export type ErrorKind = CommandError["kind"];

const ERROR_KINDS: readonly string[] = [
  "cancelled",
  "busy",
  "environment",
  "exclusionMismatch",
  "plan",
  "internal",
];

/** Commands reject with a `CommandError`; anything else counts as internal. */
export function errorKind(error: unknown): ErrorKind {
  if (typeof error === "object" && error !== null && "kind" in error) {
    const { kind } = error;
    if (typeof kind === "string" && ERROR_KINDS.includes(kind)) return kind as ErrorKind;
  }
  return "internal";
}

/** Payload of each backend event. */
export interface EventPayloads {
  [SCAN_PROGRESS_EVENT]: ScanProgress;
  [SCAN_DONE_EVENT]: ScanDone;
  [CLEAN_PROGRESS_EVENT]: CleanProgress_Serialize;
  [LARGE_FILES_PROGRESS_EVENT]: LargeFilesProgress;
  [NODE_MODULES_PROGRESS_EVENT]: NodeModulesProgress;
  [DUPLICATES_PROGRESS_EVENT]: DuplicatesProgress;
}

/** Subscribes to a backend event and passes only its payload. */
export function onEvent<K extends keyof EventPayloads>(
  name: K,
  handler: (payload: EventPayloads[K]) => void,
): Promise<UnlistenFn> {
  return listen<EventPayloads[K]>(name, (event) => {
    handler(event.payload);
  });
}

export const queryKeys = {
  diskUsage: ["disk-usage"] as const,
  dryRun: ["dry-run"] as const,
  elevated: ["elevated"] as const,
  recycleBin: ["recycle-bin"] as const,
  startup: ["startup"] as const,
  settings: ["settings"] as const,
};
