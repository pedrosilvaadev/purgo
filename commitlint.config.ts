import type { UserConfig } from "@commitlint/types";

export const scopes = [
  "repo",
  "ui",
  "scanner",
  "cleaner",
  "safety",
  "categories",
  "i18n",
  "tray",
  "startup",
  "duplicates",
  "spacelens",
  "settings",
  "history",
  "release",
  "deps",
  "ci",
  "docs",
  // Used by release-please for its own release commits.
  "main",
];

const config: UserConfig = {
  extends: ["@commitlint/config-conventional"],
  rules: {
    "scope-enum": [2, "always", scopes],
    "subject-case": [2, "always", "lower-case"],
    "subject-full-stop": [2, "never", "."],
  },
};

export default config;
