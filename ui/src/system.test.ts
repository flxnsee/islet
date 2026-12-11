import { describe, expect, it } from "vitest";
import { NO_TRAY, applyTrayPayload } from "./system";

describe("applyTrayPayload", () => {
  it("ignores payloads older than what is known", () => {
    const icons = [{ id: 1, tip: "Chat", image: "" }];
    const state = applyTrayPayload(NO_TRAY, { revision: 2, icons });
    expect(state.icons).toEqual(icons);
    expect(applyTrayPayload(state, { revision: 1, icons: [] })).toBe(state);
  });
});
