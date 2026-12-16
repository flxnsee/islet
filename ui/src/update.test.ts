import { describe, expect, it } from "vitest";
import {
  NO_UPDATE,
  type UpdatePayload,
  type UpdateState,
  applyUpdatePayload,
  islandButton,
  settingsLine,
} from "./update";

const payload = (state: UpdateState, revision = 0, portable = false): UpdatePayload => ({
  revision,
  current: "0.2.0",
  portable,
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
    expect(islandButton(payload({ kind: "unknown" }))).toBeNull();
    expect(islandButton(payload({ kind: "checking" }))).toBeNull();
    expect(islandButton(payload({ kind: "upToDate" }))).toBeNull();
    expect(islandButton(payload({ kind: "failed", version: null, error: "offline" }))).toBeNull();
  });

  it("offers the newer version and follows the download", () => {
    expect(islandButton(payload({ kind: "available", version: "0.3.0" }))).toEqual({
      label: "Update to 0.3.0",
      busy: false,
      command: "install",
    });
    const downloading = (percent: number | null): UpdatePayload =>
      payload({ kind: "downloading", version: "0.3.0", percent });
    expect(islandButton(downloading(42))).toMatchObject({ label: "Downloading 42%", busy: true });
    expect(islandButton(downloading(null))?.label).toBe("Downloading…");
    expect(islandButton(payload({ kind: "failed", version: "0.3.0", error: "lost" }))).toMatchObject({
      busy: false,
      command: "install",
    });
  });

  it("offers a download in a portable copy", () => {
    expect(islandButton(payload({ kind: "available", version: "0.3.0" }, 0, true))?.label).toBe(
      "Download 0.3.0",
    );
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

  it("downloads by hand in a portable copy", () => {
    expect(settingsLine(payload({ kind: "available", version: "0.3.0" }, 0, true))).toEqual({
      text: "Islet 0.3.0 is out",
      button: { label: "Download", busy: false, command: "install" },
    });
  });
});
