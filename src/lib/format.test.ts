import { describe, expect, it } from "vitest";
import { formatCount, formatElapsed, formatSize, ratio } from "./format";

describe("formatSize", () => {
  it("uses powers of 1024 and the locale decimal separator", () => {
    expect(formatSize(1_610_612_736, "pt-BR")).toBe("1,5 GB");
    expect(formatSize(1_610_612_736, "en")).toBe("1.5 GB");
  });

  it("keeps fewer decimals as values grow", () => {
    expect(formatSize(512, "en")).toBe("512 B");
    expect(formatSize(1536, "en")).toBe("1.5 KB");
    expect(formatSize(12.34 * 1024 ** 2, "en")).toBe("12.3 MB");
    expect(formatSize(345.6 * 1024 ** 3, "en")).toBe("346 GB");
  });

  it("treats zero, negative and invalid values as 0 B", () => {
    expect(formatSize(0, "en")).toBe("0 B");
    expect(formatSize(-5, "en")).toBe("0 B");
    expect(formatSize(Number.NaN, "en")).toBe("0 B");
  });
});

describe("formatCount", () => {
  it("groups digits by locale", () => {
    expect(formatCount(12_345, "pt-BR")).toBe("12.345");
    expect(formatCount(12_345, "en")).toBe("12,345");
  });
});

describe("ratio", () => {
  it("clamps to 0..1", () => {
    expect(ratio(5, 10)).toBe(0.5);
    expect(ratio(20, 10)).toBe(1);
    expect(ratio(1, 0)).toBe(0);
  });
});

describe("formatElapsed", () => {
  it("formats minutes and hours", () => {
    expect(formatElapsed(0)).toBe("0:00");
    expect(formatElapsed(65_900)).toBe("1:05");
    expect(formatElapsed(3_725_000)).toBe("1:02:05");
  });
});
