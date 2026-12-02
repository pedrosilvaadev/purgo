import catalog from "../../../src-tauri/src/categories/catalog.json";
import type { Group } from "../../lib/bindings";

/** What the UI needs from the catalog before a scan returns (names for progress). */
export interface CatalogEntry {
  id: string;
  group: Group;
  nameKey: string;
}

/**
 * The catalog embedded in the backend is the single source of truth; the UI reads the same
 * JSON only to name categories while their progress events arrive.
 */
export const CATALOG: readonly CatalogEntry[] = (
  catalog.categories as { id: string; group: string; nameKey: string }[]
).map((c) => ({ id: c.id, group: c.group as Group, nameKey: c.nameKey }));

export const GROUPS: readonly Group[] = ["system", "dev", "apps", "browsers"];

export function catalogEntry(id: string): CatalogEntry | undefined {
  return CATALOG.find((c) => c.id === id);
}
