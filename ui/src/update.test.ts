import { describe, expect, it } from "vitest";
import {
  NO_UPDATE,
  type UpdatePayload,
  type UpdateState,
  applyUpdatePayload,
  islandButton,
  settingsLine,
} from "./update";

const payload = (state: UpdateState, revision = 0): UpdatePayload => ({
  revision,
  current: "0.2.0",
  state,
});

describe("applyUpdatePayload", () => {
  it("takes only newer payloads", () => {
    const first = payload({ kind: "upToDate" }, 1);
    expect(applyUpdatePayload(NO_UPDATE, first)).toBe(first);
    expect(applyUpdatePayload(first, payload({ kind: "checking" }, 0))).toBe(first);
  });
});

describe("islandButton", () => {
  it("stays quiet unless there is something to install", () => {
    expect(islandButton({ kind: "unknown" })).toBeNull();
    expect(islandButton({ kind: "checking" })).toBeNull();
    expect(islandButton({ kind: "upToDate" })).toBeNull();
    expect(islandButton({ kind: "failed", version: null, error: "offline" })).toBeNull();
  });

  it("offers the newer version and follows the download", () => {
    expect(islandButton({ kind: "available", version: "0.3.0" })).toEqual({
      label: "Update to 0.3.0",
      busy: false,
      command: "install",
    });
    expect(islandButton({ kind: "downloading", version: "0.3.0", percent: 42 })).toMatchObject({
      label: "Downloading 42%",
      busy: true,
    });
    expect(islandButton({ kind: "downloading", version: "0.3.0", percent: null })?.label).toBe(
      "Downloading…",
    );
    expect(islandButton({ kind: "failed", version: "0.3.0", error: "lost" })).toMatchObject({
      busy: false,
      command: "install",
    });
  });
});

describe("settingsLine", () => {
  it("names the version running and offers a check", () => {
    expect(settingsLine(payload({ kind: "unknown" }))).toEqual({
      text: "Islet 0.2.0",
      button: { label: "Check now", busy: false, command: "check" },
    });
    expect(settingsLine(payload({ kind: "upToDate" })).text).toBe("Islet 0.2.0 is the newest");
    expect(settingsLine(payload({ kind: "checking" })).button.busy).toBe(true);
  });

  it("installs a newer version, and retries what failed", () => {
    expect(settingsLine(payload({ kind: "available", version: "0.3.0" }))).toEqual({
      text: "Islet 0.3.0 is out",
      button: { label: "Update", busy: false, command: "install" },
    });
    expect(settingsLine(payload({ kind: "failed", version: "0.3.0", error: "lost" }))).toEqual({
      text: "Could not update to 0.3.0",
      button: { label: "Try again", busy: false, command: "install" },
    });
    expect(
      settingsLine(payload({ kind: "failed", version: null, error: "offline" })).button.command,
    ).toBe("check");
  });
});
