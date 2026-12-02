import { act, renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import { resolveTheme, useThemeStore } from "./store";
import { useApplyTheme } from "./useApplyTheme";

describe("theme", () => {
  beforeEach(() => {
    useThemeStore.setState({ mode: "auto" });
  });

  it("auto follows the system preference", () => {
    expect(resolveTheme("auto", true)).toBe("dark");
    expect(resolveTheme("auto", false)).toBe("light");
    expect(resolveTheme("light", true)).toBe("light");
  });

  it("writes the resolved theme to <html data-theme>", () => {
    renderHook(() => useApplyTheme());
    act(() => {
      useThemeStore.getState().setMode("dark");
    });
    expect(document.documentElement.dataset.theme).toBe("dark");
    act(() => {
      useThemeStore.getState().setMode("light");
    });
    expect(document.documentElement.dataset.theme).toBe("light");
  });
});
