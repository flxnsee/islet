// @ts-expect-error Vitest runs in Node; the application only includes browser types.
import { readFileSync, readdirSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { accentStyles, onDark, onLight } from "./accent";
import { contrast } from "./color";

const read = (path: string): string => readFileSync(new URL(path, import.meta.url), "utf8");
const THEMES: string[] = readdirSync(new URL("../../themes", import.meta.url));

/** Easy ones, hard ones, and every colour the settings window offers. */
const PICKS = [
  "#000000", "#ffffff", "#ffff00", "#0000ff", "#00ff00", "#ff0000", "#0078d4", "#808080",
  ...[...read("../settings.html").matchAll(/data-value="(#[0-9a-f]{6})"/g)].map((match) => match[1] ?? ""),
];

/** The line's colours in every built-in look, light ones first. */
const surfaces = ["./style.css", ...THEMES.map((id) => `../../themes/${id}/style.css`)].map((path) =>
  [...read(path).matchAll(/--surface: (#[0-9a-f]{6});/g)].map((match) => match[1] ?? ""),
);

describe("contrast", () => {
  it("is WCAG's", () => {
    expect(contrast("#000000", "#ffffff")).toBeCloseTo(21);
    expect(contrast("#777777", "#ffffff")).toBeCloseTo(4.48, 2);
    expect(contrast("#123456", "#123456")).toBe(1);
  });
});

describe("a chosen colour", () => {
  it("reads on the line of every built-in theme, light and dark", () => {
    expect(PICKS.length).toBeGreaterThan(8);
    expect(surfaces.length).toBeGreaterThan(4);
    for (const [light, dark] of surfaces) {
      for (const pick of PICKS) {
        expect(contrast(onLight(pick), light ?? ""), `${pick} on ${light}`).toBeGreaterThanOrEqual(4.5);
        expect(contrast(onDark(pick), dark ?? ""), `${pick} on ${dark}`).toBeGreaterThanOrEqual(4.5);
      }
    }
  });

  it("has readable words on it", () => {
    for (const pick of PICKS) {
      expect(contrast(onLight(pick), "#ffffff")).toBeGreaterThanOrEqual(4.5);
    }
  });

  it("stays as it is where it already reads", () => {
    expect(onLight("#7a1f4b")).toBe("#7a1f4b");
    expect(onDark("#ffd9a0")).toBe("#ffd9a0");
  });

  it("keeps its hue when it gets darker", () => {
    // Pure yellow has no blue, and as much red as green.
    expect(onLight("#ffff00")).toMatch(/^#([0-9a-f]{2})\1(?:00)$/);
  });
});

describe("accentStyles", () => {
  it("leaves the theme's colour alone", () => {
    expect(accentStyles("theme", "#0078d4")).toBe("");
  });

  it("follows Windows once its colour is known", () => {
    expect(accentStyles("windows", null)).toBe("");
    expect(accentStyles("windows", "#0078d4")).toBe(accentStyles("#0078d4", null));
  });

  it("has one shade for light and one for dark", () => {
    const [light, dark] = accentStyles("#3f7fd6", null).split("@media (prefers-color-scheme: dark)");
    expect(light).toContain(`--accent: ${onLight("#3f7fd6")} !important`);
    expect(dark).toContain(`--accent: ${onDark("#3f7fd6")} !important`);
  });
});
