import { describe, expect, it } from "vitest";
import { fold, matches } from "./settingsSearch";

describe("fold", () => {
  it("evens out capitals, accents and spaces", () => {
    expect(fold("  Café \n Crème ")).toBe("cafe creme");
  });
});

describe("matches", () => {
  const text = "Hide in fullscreen apps and games full screen video";

  it("finds words in any order, half typed too", () => {
    expect(matches(text, "games hide")).toBe(true);
    expect(matches(text, "FULLSC")).toBe(true);
  });

  it("needs every word", () => {
    expect(matches(text, "hide lyrics")).toBe(false);
  });

  it("takes anything for an empty search", () => {
    expect(matches(text, "  ")).toBe(true);
  });
});
