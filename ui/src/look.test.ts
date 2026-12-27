import { describe, expect, it } from "vitest";
import { accentStyles } from "./accent";
import { paletteFor } from "./background";
import { contrast } from "./color";
import { lookStyles } from "./look";
import { DEFAULT_SETTINGS } from "./settings";

const LOOK = DEFAULT_SETTINGS.look;

describe("lookStyles", () => {
  it("adds nothing by default", () => {
    expect(lookStyles(LOOK, "#0078d4")).toBe("");
  });

  it("makes the corners less round", () => {
    expect(lookStyles({ ...LOOK, corners: "square" }, null)).toBe(":root { --round: 0.2 !important; }");
  });

  it("fits a chosen accent to the theme's background", () => {
    expect(lookStyles({ ...LOOK, accent: "#3f7fd6" }, null)).toBe(accentStyles("#3f7fd6", null));
  });

  it("fits a chosen accent to a chosen background", () => {
    for (const background of ["#3f7fd6", "#ffffff", "#101113", "#767676"] as const) {
      const styles = lookStyles({ ...LOOK, background, accent: "#3f7fd6" }, null);
      const shade = /--accent: (#[0-9a-f]{6})/.exec(styles)?.[1] ?? "";
      const { surface, surface2 } = paletteFor(background, "none");
      expect(contrast(shade, surface)).toBeGreaterThanOrEqual(4.5);
      expect(contrast(shade, surface2)).toBeGreaterThanOrEqual(4.5);
    }
  });

  it("follows Windows' colour on a chosen background too", () => {
    const look = { ...LOOK, background: "#101113", accent: "windows" } as const;
    expect(lookStyles(look, "#0078d4")).toContain("--accent");
    expect(lookStyles(look, null)).not.toContain("--accent:");
  });
});
