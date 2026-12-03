import type { CategoryResult } from "../features/scan/store";
import { GB } from "./utils";

/** A scan result with sensible defaults. */
export function category(overrides: Partial<CategoryResult> & { id: string }): CategoryResult {
  return {
    group: "dev",
    nameKey: "category.npm.name",
    noteKey: null,
    mode: "contents",
    bytes: GB,
    files: 10,
    errors: 0,
    paths: [`C:\\Users\\me\\AppData\\Local\\${overrides.id}`],
    defaultChecked: true,
    requiresAdmin: false,
    blockedByProcess: null,
    autoSafe: false,
    risk: "safe",
    ...overrides,
  };
}

/** A small scan covering the four groups. */
export function sampleResults(): CategoryResult[] {
  return [
    category({
      id: "user-temp",
      group: "system",
      nameKey: "category.userTemp.name",
      bytes: 2 * GB,
    }),
    category({
      id: "windows-temp",
      group: "system",
      nameKey: "category.windowsTemp.name",
      bytes: GB / 2,
      requiresAdmin: true,
      risk: "advanced",
    }),
    category({ id: "npm", group: "dev", nameKey: "category.npm.name", bytes: 3 * GB }),
    category({
      id: "nuget",
      group: "dev",
      nameKey: "category.nuget.name",
      noteKey: "category.reviewFirst.note",
      bytes: GB,
      defaultChecked: false,
      risk: "caution",
    }),
    category({
      id: "vscode",
      group: "apps",
      nameKey: "category.vscode.name",
      bytes: GB / 4,
      defaultChecked: false,
      blockedByProcess: "Code",
    }),
    category({ id: "chrome", group: "browsers", nameKey: "category.chrome.name", bytes: GB / 4 }),
    category({ id: "firefox", group: "browsers", nameKey: "category.firefox.name", bytes: 0 }),
  ];
}
