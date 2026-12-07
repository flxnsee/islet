import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** Apps using each sensor, by display name. */
export interface SensorApps {
  camera: string[];
  microphone: string[];
}

export type Sensor = keyof SensorApps;

/** What Rust sends, as a `privacy-changed` event or from `privacy_state`. */
export interface PrivacyPayload {
  revision: number;
  apps: SensorApps;
  /** The apps that just started, when the island should pop up. */
  started: SensorApps | null;
}

/** What the UI knows about camera and microphone use. */
export interface PrivacyStatus {
  apps: SensorApps;
  /** Revision of the payload that set `apps`. */
  revision: number;
}

export const NO_SENSORS: SensorApps = { camera: [], microphone: [] };

export const NO_PRIVACY: PrivacyStatus = { apps: NO_SENSORS, revision: -1 };

/** How long the popup naming the app stays up, in milliseconds. */
export const PRIVACY_ALERT_DURATION = 3000;

/**
 * Merges `payload` into `state`. Payloads may arrive out of order (the
 * initial `privacy_state` reply can race the first events), so anything
 * older than what is known is ignored and `state` is returned unchanged.
 */
export function applyPrivacyPayload(state: PrivacyStatus, payload: PrivacyPayload): PrivacyStatus {
  if (payload.revision <= state.revision) {
    return state;
  }
  return { apps: payload.apps, revision: payload.revision };
}

/** The sensors in use, camera first, each shown as one dot. */
export function activeSensors(apps: SensorApps): Sensor[] {
  const sensors: Sensor[] = [];
  if (apps.camera.length > 0) {
    sensors.push("camera");
  }
  if (apps.microphone.length > 0) {
    sensors.push("microphone");
  }
  return sensors;
}

/** Read out by screen readers for the indicator dots. */
export function describeIndicator(apps: SensorApps): string {
  return activeSensors(apps)
    .map((sensor) => `${SENSOR_NAMES[sensor]} in use by ${listApps(apps[sensor])}`)
    .join(". ");
}

export interface PrivacyAlertLook {
  /** Picks the colour and icon: the camera wins when both started. */
  sensor: Sensor;
  title: string;
  apps: string;
}

/** The popup for apps that just started using a sensor. */
export function describeStarted(started: SensorApps): PrivacyAlertLook {
  const camera = started.camera.length > 0;
  const microphone = started.microphone.length > 0;
  const names = [...new Set([...started.camera, ...started.microphone])];
  return {
    sensor: camera ? "camera" : "microphone",
    title: camera && microphone ? "Camera and mic" : camera ? "Camera" : "Microphone",
    apps: listApps(names),
  };
}

const SENSOR_NAMES: Record<Sensor, string> = {
  camera: "Camera",
  microphone: "Microphone",
};

function listApps(names: string[]): string {
  if (names.length <= 2) {
    return names.join(" and ");
  }
  return `${names[0]} and ${names.length - 1} more`;
}

/**
 * Calls `onChange` with the sensors in use now and whenever they change,
 * with the apps that started when the change should pop up the island.
 * Does nothing outside Tauri.
 */
export async function watchPrivacy(
  onChange: (status: PrivacyStatus, started: SensorApps | null) => void,
): Promise<void> {
  if (!isTauri()) {
    return;
  }
  let status = NO_PRIVACY;
  const apply = (payload: PrivacyPayload): void => {
    const next = applyPrivacyPayload(status, payload);
    if (next !== status) {
      status = next;
      onChange(status, payload.started);
    }
  };

  // Listen first so no change between the two calls is lost.
  await listen<PrivacyPayload>("privacy-changed", (event) => apply(event.payload));
  apply(await invoke<PrivacyPayload>("privacy_state"));
}
