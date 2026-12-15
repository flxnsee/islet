import { describe, expect, it } from "vitest";
import { dominantHue } from "./artTint";

type Rgba = [number, number, number, number];

/** `count` pixels of one colour after another, as a canvas gives them. */
function pixels(...runs: [Rgba, number][]): Uint8ClampedArray {
  const out: number[] = [];
  for (const [colour, count] of runs) {
    for (let i = 0; i < count; i++) {
      out.push(...colour);
    }
  }
  return new Uint8ClampedArray(out);
}

const RED: Rgba = [230, 40, 40, 255];
const GREEN: Rgba = [40, 170, 80, 255];
const BLUE: Rgba = [40, 80, 230, 255];
const GREY: Rgba = [128, 128, 128, 255];
const BLACK: Rgba = [8, 8, 8, 255];

function near(hue: number | null, expected: number): void {
  expect(hue).not.toBeNull();
  const diff = Math.abs((((hue ?? 0) - expected + 540) % 360) - 180);
  expect(diff).toBeLessThan(8);
}

describe("dominantHue", () => {
  it("finds the hue of a single colour", () => {
    near(dominantHue(pixels([RED, 100])), 27);
    near(dominantHue(pixels([GREEN, 100])), 148);
    near(dominantHue(pixels([BLUE, 100])), 265);
  });

  it("returns null for grey, black and empty art", () => {
    expect(dominantHue(pixels([GREY, 50], [BLACK, 50]))).toBeNull();
    expect(dominantHue(new Uint8ClampedArray())).toBeNull();
  });

  it("keeps the main colour instead of blending two", () => {
    near(dominantHue(pixels([BLUE, 70], [RED, 30])), 265);
  });

  it("finds a small coloured logo on a dark cover", () => {
    near(dominantHue(pixels([BLACK, 90], [RED, 10])), 27);
  });

  it("ignores transparent pixels", () => {
    near(dominantHue(pixels([[0, 200, 0, 0], 90], [BLUE, 10])), 265);
  });
});
