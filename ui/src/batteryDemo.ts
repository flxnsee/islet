import type { BatteryAlert, BatteryReading, BatteryStatus } from "./battery";

/**
 * Development only: drives the battery popup from the keyboard so it can be
 * styled in a normal browser.
 *
 * - `c` plugs the charger in or out
 * - `f` finishes charging
 * - `l` drops to the low level, `k` to the critical level
 */
export function startBatteryDemo(
  show: (status: BatteryStatus, alert: BatteryAlert | null) => void,
): void {
  let reading: BatteryReading = { percent: 64, pluggedIn: false, charging: false };
  let revision = 0;

  const emit = (next: BatteryReading, alert: BatteryAlert | null): void => {
    reading = next;
    revision += 1;
    show({ battery: reading, revision }, alert);
  };

  addEventListener("keydown", (event) => {
    switch (event.key) {
      case "c": {
        const pluggedIn = !reading.pluggedIn;
        emit(
          { percent: reading.percent, pluggedIn, charging: pluggedIn && reading.percent < 100 },
          pluggedIn ? "pluggedIn" : "unplugged",
        );
        break;
      }
      case "f":
        emit({ percent: 100, pluggedIn: true, charging: false }, "charged");
        break;
      case "l":
        emit({ percent: 20, pluggedIn: false, charging: false }, "low");
        break;
      case "k":
        emit({ percent: 8, pluggedIn: false, charging: false }, "critical");
        break;
    }
  });

  emit(reading, null);
}
