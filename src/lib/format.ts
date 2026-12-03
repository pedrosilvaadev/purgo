const UNITS = ["B", "KB", "MB", "GB", "TB"] as const;

/**
 * Formats a byte count like Windows Explorer (powers of 1024), with the decimal separator of
 * the UI language: `formatSize(1610612736, "pt-BR")` → "1,5 GB".
 */
export function formatSize(bytes: number, locale: string): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return `0 ${UNITS[0]}`;
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < UNITS.length - 1) {
    value /= 1024;
    unit += 1;
  }
  const digits = unit === 0 || value >= 100 ? 0 : value >= 10 ? 1 : 2;
  const text = new Intl.NumberFormat(locale, { maximumFractionDigits: digits }).format(value);
  return `${text} ${UNITS[unit] ?? "B"}`;
}

/** Formats a count with the UI language's digit grouping: 12345 → "12.345" (pt-BR). */
export function formatCount(value: number, locale: string): string {
  return new Intl.NumberFormat(locale).format(value);
}

/** Formats a date and time: `formatDate(ms, "pt-BR")` → "02/12/2026, 14:05". */
export function formatDate(ms: number, locale: string): string {
  return new Intl.DateTimeFormat(locale, { dateStyle: "short", timeStyle: "short" }).format(
    new Date(ms),
  );
}

/** Share of `part` in `total`, from 0 to 1. */
export function ratio(part: number, total: number): number {
  if (total <= 0) return 0;
  return Math.min(1, Math.max(0, part / total));
}

/** Formats an elapsed time as `m:ss` (or `h:mm:ss` from one hour on). */
export function formatElapsed(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const seconds = String(total % 60).padStart(2, "0");
  const minutes = Math.floor(total / 60) % 60;
  const hours = Math.floor(total / 3600);
  if (hours > 0) return `${hours}:${String(minutes).padStart(2, "0")}:${seconds}`;
  return `${minutes}:${seconds}`;
}
