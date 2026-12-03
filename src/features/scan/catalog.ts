import catalog from "../../../src-tauri/src/categories/catalog.json";
import type { Group, Risk, ScanLevel } from "../../lib/bindings";

/** What the UI needs from the catalog before a scan returns (names for progress). */
export interface CatalogEntry {
  id: string;
  group: Group;
  nameKey: string;
  risk: Risk;
}

/**
 * The catalog embedded in the backend is the single source of truth; the UI reads the same
 * JSON only to name categories while their progress events arrive.
 */
export const CATALOG: readonly CatalogEntry[] = (
  catalog.categories as { id: string; group: string; nameKey: string; risk: string }[]
).map((c) => ({ id: c.id, group: c.group as Group, nameKey: c.nameKey, risk: c.risk as Risk }));

export const GROUPS: readonly Group[] = ["system", "dev", "apps", "browsers"];

export const SCAN_LEVELS: readonly ScanLevel[] = ["simple", "medium", "complete"];

/** Same rule as the backend: simple is safe, medium adds caution, complete is everything. */
export function levelIncludes(level: ScanLevel, risk: Risk): boolean {
  if (level === "complete") return true;
  if (level === "medium") return risk !== "advanced";
  return risk === "safe";
}

export function catalogEntry(id: string): CatalogEntry | undefined {
  return CATALOG.find((c) => c.id === id);
}
