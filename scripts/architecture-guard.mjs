// Architecture guard (PLAN.md section 4): only safety.rs and cleaner.rs may delete files.
// Fails if `remove_file`, `remove_dir` or `trash::` appears in any other Rust source file.
import { readdirSync, readFileSync } from "node:fs";
import { join, relative, sep } from "node:path";

const ROOT = join(import.meta.dirname, "..", "src-tauri", "src");
const ALLOWED = new Set(["safety.rs", "cleaner.rs"].map((f) => join(ROOT, f)));
const FORBIDDEN = /\b(remove_file|remove_dir(_all)?)\b|\btrash::/;

/** @param {string} dir @returns {string[]} */
function rustFiles(dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) return rustFiles(path);
    return entry.name.endsWith(".rs") ? [path] : [];
  });
}

const violations = [];
for (const file of rustFiles(ROOT)) {
  if (ALLOWED.has(file)) continue;
  readFileSync(file, "utf8")
    .split(/\r?\n/)
    .forEach((line, index) => {
      if (FORBIDDEN.test(line)) {
        const rel = relative(join(ROOT, "..", ".."), file)
          .split(sep)
          .join("/");
        violations.push(`${rel}:${index + 1}: ${line.trim()}`);
      }
    });
}

if (violations.length > 0) {
  console.error("Deletion APIs used outside safety.rs / cleaner.rs:\n");
  for (const v of violations) console.error(`  ${v}`);
  console.error("\nRoute every deletion through safety::authorize() and cleaner.rs.");
  process.exit(1);
}
console.log("architecture guard: ok");
