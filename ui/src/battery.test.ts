import { describe, expect, it } from "vitest";
import {
  type BatteryPayload,
  type BatteryReading,
  NO_BATTERY,
  alertDuration,
  applyBatteryPayload,
  describeBattery,
} from "./battery";

const reading = (percent: number, pluggedIn = false, charging = pluggedIn): BatteryReading => ({
  percent,
  pluggedIn,
  charging,
});

const payload = (revision: number, battery: BatteryReading | null): BatteryPayload => ({
  revision,
  battery,
  alert: null,
});

describe("applyBatteryPayload", () => {
  it("takes newer payloads", () => {
    const state = applyBatteryPayload(NO_BATTERY, payload(1, reading(50)));
    expect(state).toEqual({ battery: reading(50), revision: 1 });
  });

  it("ignores payloads older than what is known", () => {
    const state = applyBatteryPayload(NO_BATTERY, payload(3, reading(48)));
    expect(applyBatteryPayload(state, payload(2, reading(50)))).toBe(state);
    expect(applyBatteryPayload(state, payload(3, reading(50)))).toBe(state);
  });

  it("accepts the startup snapshot before any change", () => {
    const state = applyBatteryPayload(NO_BATTERY, payload(0, null));
    expect(state).toEqual({ battery: null, revision: 0 });
  });
});

describe("describeBattery", () => {
  it("names the alert", () => {
    expect(describeBattery(reading(100, true, false), "charged").text).toBe("Fully charged");
    expect(describeBattery(reading(20), "low").text).toBe("Low battery");
    expect(describeBattery(reading(8), "critical").text).toBe("Battery critical");
    expect(describeBattery(reading(70), "unplugged").text).toBe("On battery");
  });

  it("follows the charger once plugged in", () => {
    expect(describeBattery(reading(70, true, false), "pluggedIn").text).toBe("Plugged in");
    expect(describeBattery(reading(70, true, true), "pluggedIn").text).toBe("Charging");
  });

  it("colours by power source and level", () => {
    expect(describeBattery(reading(10, true), "pluggedIn").tone).toBe("charging");
    expect(describeBattery(reading(21), null).tone).toBe("normal");
    expect(describeBattery(reading(20), "low").tone).toBe("low");
  });
});

describe("alertDuration", () => {
  it("keeps warnings up longer", () => {
    expect(alertDuration("low")).toBeGreaterThan(alertDuration("pluggedIn"));
    expect(alertDuration("critical")).toBe(alertDuration("low"));
  });
});
