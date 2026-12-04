import { isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type LevelKind = "volume" | "brightness";

/** What Rust sends as a `level-changed` event. */
export interface Level {
  kind: LevelKind;
  /** From 0 to 100. */
  percent: number;
  /** Whether the output is muted. Always `false` for brightness. */
  muted: boolean;
}

/** Which icon the popup shows. */
export type LevelIcon = "muted" | "volumeLow" | "volumeMid" | "volumeHigh" | "brightness";

export interface LevelLook {
  icon: LevelIcon;
  /** How full the bar is, from 0 to 100. Empty while muted. */
  fill: number;
  /** Text next to the bar. */
  text: string;
  /** Read out by screen readers. */
  label: string;
}

/**
 * How long the popup stays up after the last change, in milliseconds.
 * Holding a key keeps it up, since every change restarts the timer.
 */
export const LEVEL_DURATION = 1500;

/** Picks the icon, bar and text for `level`. */
export function describeLevel(level: Level): LevelLook {
  const percent = Math.min(Math.max(Math.round(level.percent), 0), 100);
  if (level.kind === "brightness") {
    return {
      icon: "brightness",
      fill: percent,
      text: `${percent}`,
      label: `Brightness ${percent}%`,
    };
  }
  if (level.muted) {
    return { icon: "muted", fill: 0, text: "Muted", label: "Volume muted" };
  }
  return {
    icon: volumeIcon(percent),
    fill: percent,
    text: `${percent}`,
    label: `Volume ${percent}%`,
  };
}

function volumeIcon(percent: number): LevelIcon {
  if (percent === 0) {
    return "muted";
  }
  if (percent < 34) {
    return "volumeLow";
  }
  return percent < 67 ? "volumeMid" : "volumeHigh";
}

/** Calls `onChange` whenever the user changes the volume or brightness. Does nothing outside Tauri. */
export async function watchLevels(onChange: (level: Level) => void): Promise<void> {
  if (!isTauri()) {
    return;
  }
  await listen<Level>("level-changed", (event) => onChange(event.payload));
}
