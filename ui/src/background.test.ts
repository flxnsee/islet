// @ts-expect-error Vitest runs in Node; the application only includes browser types.
import { readFileSync, readdirSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { type SeeThrough, SOLID, backgroundStyles, isDark, paletteFor } from "./background";
import { contrast, over } from "./color";

const read = (path: string): string => readFileSync(new URL(path, import.meta.url), "utf8");
const THEMES: string[] = readdirSync(new URL("../../themes", import.meta.url));
const AMOUNTS = Object.keys(SOLID) as SeeThrough[];

/** Every shade of a coarse colour cube, and the greys around the middle. */
const COLORS = [
  ...["00", "33", "66", "99", "cc", "ff"].flatMap((r, _, all) =>
    all.flatMap((g) => all.map((b) => `#${r}${g}${b}`)),
  ),
  ...["70", "74", "75", "76", "77", "78", "80"].map((c) => `#${c}${c}${c}`),
];

describe("isDark", () => {
  it("agrees with Rust", () => {
    // The same colours as in `background.rs`.
    expect(["#000000", "#0000ff", "#757575"].every(isDark)).toBe(true);
    expect(["#767676", "#ff0000", "#ffffff"].some(isDark)).toBe(false);
  });
});

describe("a background of the user's own", () => {
  it("is worn exactly as picked", () => {
    expect(paletteFor("#3f7fd6", "none").surface).toBe("#3f7fd6");
  });

  it("keeps text readable whatever the colour, and whatever is behind the line", () => {
    for (const color of COLORS) {
      for (const amount of AMOUNTS) {
        const { surface, surface2, ink, ink2, solid } = paletteFor(color, amount);
        const line = ["#000000", "#ffffff"].map((behind) => over(color, behind, solid));
        for (const under of [surface, surface2, ...line]) {
          for (const text of [ink, ink2]) {
            expect(contrast(text, under), `${text} on ${under}, ${color} ${amount}`).toBeGreaterThanOrEqual(4.5);
          }
        }
      }
    }
  });

  it("shows less of what is behind only where the text needs it", () => {
    expect(paletteFor("#ffffff", "more").solid).toBe(SOLID.more);
    expect(paletteFor("#101113", "more").solid).toBe(SOLID.more);
    expect(paletteFor("#777777", "more").solid).toBeGreaterThan(95);
    expect(paletteFor("#777777", "none").solid).toBe(100);
  });
});

describe("a see-through line", () => {
  it("keeps the text of every built-in theme readable", () => {
    const looks = ["./style.css", ...THEMES.map((id) => `../../themes/${id}/style.css`)];
    expect(looks.length).toBeGreaterThan(4);
    for (const path of looks) {
      const all = (name: string): string[] =>
        [...read(path).matchAll(new RegExp(`--${name}: (#[0-9a-f]{6});`, "g"))].map((match) => match[1] ?? "");
      const inks = all("ink");
      all("surface").forEach((surface, at) => {
        for (const behind of ["#000000", "#ffffff"]) {
          expect(contrast(inks[at] ?? "", over(surface, behind, SOLID.more)), `${path} on ${behind}`).toBeGreaterThanOrEqual(4.5);
        }
      });
    }
  });
});

describe("backgroundStyles", () => {
  it("leaves the theme's line alone", () => {
    expect(backgroundStyles("theme", "none")).toBe("");
  });

  it("can only let the theme's line show what is behind", () => {
    const styles = backgroundStyles("theme", "more");
    expect(styles).toContain(`--solid: ${SOLID.more}%`);
    expect(styles).not.toContain("--surface:");
  });
});
