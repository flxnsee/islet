import type { PrivacyStatus, SensorApps } from "./privacy";

/**
 * Development only: drives the privacy indicator from the keyboard so it
 * can be styled in a normal browser.
 *
 * - `m` starts or stops a voice chat on the microphone
 * - `v` starts or stops a video call on the camera and microphone
 * - `n` adds or removes a browser on the microphone
 */
export function startPrivacyDemo(
  show: (status: PrivacyStatus, started: SensorApps | null) => void,
): void {
  const using = { camera: new Set<string>(), microphone: new Set<string>() };
  let revision = 0;

  const toggle = (app: string, sensors: (keyof SensorApps)[]): void => {
    const starting = !sensors.every((sensor) => using[sensor].has(app));
    const started: SensorApps = { camera: [], microphone: [] };
    for (const sensor of sensors) {
      if (starting) {
        using[sensor].add(app);
        started[sensor].push(app);
      } else {
        using[sensor].delete(app);
      }
    }
    revision += 1;
    show(
      {
        apps: { camera: [...using.camera].sort(), microphone: [...using.microphone].sort() },
        revision,
      },
      starting ? started : null,
    );
  };

  addEventListener("keydown", (event) => {
    switch (event.key) {
      case "m":
        toggle("Discord", ["microphone"]);
        break;
      case "v":
        toggle("Zoom", ["camera", "microphone"]);
        break;
      case "n":
        toggle("Google Chrome", ["microphone"]);
        break;
    }
  });
}
