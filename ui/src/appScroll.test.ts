import { expect, it } from "vitest";
import { revealOffset } from "./appScroll";

it("reveals the active app at either edge and leaves visible apps in place", () => {
  expect(revealOffset(0, 640, 1178, 36)).toBe(574);
  expect(revealOffset(574, 640, 38, 36)).toBe(38);
  expect(revealOffset(38, 640, 76, 36)).toBe(38);
  expect(revealOffset(38, 240, 266, 36)).toBe(62);
});
