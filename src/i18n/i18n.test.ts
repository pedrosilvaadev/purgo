import { describe, expect, it } from "vitest";
import catalog from "../../src-tauri/src/categories/catalog.json";
import en from "./en.json";
import ptBR from "./pt-BR.json";
import i18n, { detectLanguage, useLanguageStore } from ".";

type Tree = { [key: string]: string | Tree };

function keys(tree: Tree, prefix = ""): string[] {
  return Object.entries(tree).flatMap(([k, v]) =>
    typeof v === "string" ? [`${prefix}${k}`] : keys(v, `${prefix}${k}.`),
  );
}

function lookup(tree: Tree, key: string): unknown {
  return key.split(".").reduce<unknown>((node, part) => {
    if (node && typeof node === "object") return (node as Tree)[part];
    return undefined;
  }, tree);
}

describe("translations", () => {
  it("pt-BR and en have exactly the same keys", () => {
    expect(keys(ptBR as Tree).sort()).toEqual(keys(en as Tree).sort());
  });

  it("no translation is empty", () => {
    for (const tree of [ptBR, en] as Tree[]) {
      for (const key of keys(tree)) expect(lookup(tree, key), key).not.toBe("");
    }
  });

  it("every catalog nameKey and noteKey is translated in both languages", () => {
    for (const category of catalog.categories as { nameKey: string; noteKey?: string }[]) {
      for (const key of [category.nameKey, category.noteKey]) {
        if (key === undefined) continue;
        expect(typeof lookup(ptBR as Tree, key), `pt-BR ${key}`).toBe("string");
        expect(typeof lookup(en as Tree, key), `en ${key}`).toBe("string");
      }
    }
  });
});

describe("language detection", () => {
  it("maps any Portuguese to pt-BR and falls back to English", () => {
    expect(detectLanguage(["pt-PT"])).toBe("pt-BR");
    expect(detectLanguage(["pt-BR", "en-US"])).toBe("pt-BR");
    expect(detectLanguage(["en-GB"])).toBe("en");
    expect(detectLanguage(["de-DE", "pt-BR"])).toBe("pt-BR");
    expect(detectLanguage(["de-DE"])).toBe("en");
    expect(detectLanguage([])).toBe("en");
  });

  it("switching the preference changes the UI language and <html lang>", () => {
    useLanguageStore.getState().setPreference("pt-BR");
    expect(i18n.t("group.dev")).toBe("Desenvolvimento");
    expect(document.documentElement.lang).toBe("pt-BR");
    useLanguageStore.getState().setPreference("en");
    expect(i18n.t("group.dev")).toBe("Development");
  });
});
