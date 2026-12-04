import type { Level } from "./level";

/**
 * Development only: drives the volume and brightness popup from the
 * keyboard so it can be styled in a normal browser.
 *
 * - `ArrowUp` and `ArrowDown` change the volume, `m` mutes
 * - `]` and `[` change the brightness
 */
export function startLevelDemo(show: (level: Level) => void): void {
  let volume = 40;
  let muted = false;
  let brightness = 70;

  const step = (value: number, by: number): number => Math.min(Math.max(value + by, 0), 100);

  addEventListener("keydown", (event) => {
    switch (event.key) {
      case "ArrowUp":
      case "ArrowDown":
        volume = step(volume, event.key === "ArrowUp" ? 2 : -2);
        muted = false;
        show({ kind: "volume", percent: volume, muted });
        break;
      case "m":
        muted = !muted;
        show({ kind: "volume", percent: volume, muted });
        break;
      case "]":
      case "[":
        brightness = step(brightness, event.key === "]" ? 10 : -10);
        show({ kind: "brightness", percent: brightness, muted: false });
        break;
    }
  });
}
