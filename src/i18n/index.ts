import i18n, { type ParseKeys } from "i18next";
import { initReactI18next, useTranslation } from "react-i18next";
import { create } from "zustand";
import { persist } from "zustand/middleware";
import en from "./en.json";
import ptBR from "./pt-BR.json";

export const LANGUAGES = ["pt-BR", "en"] as const;
export type Language = (typeof LANGUAGES)[number];
export type LanguagePreference = Language | "auto";

export const resources = {
  "pt-BR": { translation: ptBR },
  en: { translation: en },
} as const;

/** Picks the UI language from the system languages: any Portuguese → pt-BR, otherwise en. */
export function detectLanguage(systemLanguages: readonly string[]): Language {
  for (const tag of systemLanguages) {
    const lower = tag.toLowerCase();
    if (lower.startsWith("pt")) return "pt-BR";
    if (lower.startsWith("en")) return "en";
  }
  return "en";
}

function systemLanguages(): readonly string[] {
  if (typeof navigator === "undefined") return [];
  return navigator.languages.length > 0 ? navigator.languages : [navigator.language];
}

export function resolveLanguage(preference: LanguagePreference): Language {
  return preference === "auto" ? detectLanguage(systemLanguages()) : preference;
}

interface LanguageState {
  preference: LanguagePreference;
  setPreference: (preference: LanguagePreference) => void;
}

/** Language choice; "auto" follows the Windows display language. */
export const useLanguageStore = create<LanguageState>()(
  persist(
    (set) => ({
      preference: "auto",
      setPreference: (preference) => {
        set({ preference });
        void i18n.changeLanguage(resolveLanguage(preference));
      },
    }),
    { name: "limpawin.language" },
  ),
);

void i18n.use(initReactI18next).init({
  resources,
  lng: resolveLanguage(useLanguageStore.getState().preference),
  fallbackLng: "en",
  interpolation: { escapeValue: false },
  returnNull: false,
});

i18n.on("languageChanged", (lng) => {
  if (typeof document !== "undefined") document.documentElement.lang = lng;
});
if (typeof document !== "undefined") document.documentElement.lang = i18n.language;

/** Current UI language, for number and date formatting. */
export function useLocale(): Language {
  const { i18n: instance } = useTranslation();
  return (LANGUAGES as readonly string[]).includes(instance.language)
    ? (instance.language as Language)
    : "en";
}

/**
 * A translation key that comes from data (catalog `nameKey`/`noteKey`). The i18n tests check
 * that every such key exists in both languages.
 */
export function dataKey(key: string): ParseKeys {
  return key as ParseKeys;
}

export default i18n;
