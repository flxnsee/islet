import { describe, expect, it } from "vitest";
import {
  NO_PRIVACY,
  NO_SENSORS,
  type PrivacyPayload,
  type SensorApps,
  activeSensors,
  applyPrivacyPayload,
  describeIndicator,
  describeStarted,
} from "./privacy";

const apps = (camera: string[], microphone: string[]): SensorApps => ({ camera, microphone });

const payload = (revision: number, sensors: SensorApps): PrivacyPayload => ({
  revision,
  apps: sensors,
  started: null,
});

describe("applyPrivacyPayload", () => {
  it("takes newer payloads", () => {
    const state = applyPrivacyPayload(NO_PRIVACY, payload(1, apps([], ["Discord"])));
    expect(state).toEqual({ apps: apps([], ["Discord"]), revision: 1 });
  });

  it("ignores payloads older than what is known", () => {
    const state = applyPrivacyPayload(NO_PRIVACY, payload(3, apps([], ["Discord"])));
    expect(applyPrivacyPayload(state, payload(2, NO_SENSORS))).toBe(state);
    expect(applyPrivacyPayload(state, payload(3, NO_SENSORS))).toBe(state);
  });

  it("accepts the startup snapshot before any change", () => {
    const state = applyPrivacyPayload(NO_PRIVACY, payload(0, NO_SENSORS));
    expect(state).toEqual({ apps: NO_SENSORS, revision: 0 });
  });
});

describe("activeSensors", () => {
  it("lists the sensors in use, camera first", () => {
    expect(activeSensors(NO_SENSORS)).toEqual([]);
    expect(activeSensors(apps([], ["Discord"]))).toEqual(["microphone"]);
    expect(activeSensors(apps(["Zoom"], ["Zoom"]))).toEqual(["camera", "microphone"]);
  });
});

describe("describeIndicator", () => {
  it("names who uses each sensor", () => {
    expect(describeIndicator(apps(["Zoom"], ["Zoom", "Discord"]))).toBe(
      "Camera in use by Zoom. Microphone in use by Zoom and Discord",
    );
    expect(describeIndicator(NO_SENSORS)).toBe("");
  });
});

describe("describeStarted", () => {
  it("names the microphone app", () => {
    expect(describeStarted(apps([], ["Discord"]))).toEqual({
      sensor: "microphone",
      title: "Microphone",
      apps: "Discord",
    });
  });

  it("puts the camera first and lists each app once", () => {
    expect(describeStarted(apps(["Zoom"], ["Zoom"]))).toEqual({
      sensor: "camera",
      title: "Camera and mic",
      apps: "Zoom",
    });
    expect(describeStarted(apps(["Teams"], []))).toMatchObject({ title: "Camera" });
  });

  it("shortens long lists", () => {
    expect(describeStarted(apps([], ["Chrome", "Discord"])).apps).toBe("Chrome and Discord");
    expect(describeStarted(apps([], ["Chrome", "Discord", "OBS"])).apps).toBe(
      "Chrome and 2 more",
    );
  });
});
