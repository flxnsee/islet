import { invoke, isTauri } from "@tauri-apps/api/core";
import type { TaskbarItem } from "./apps";

/** How long the pointer rests on a running app before its previews open. */
export const PREVIEW_DELAY = 400;

/**
 * Most windows shown as previews. An app with more opens the menu of its
 * windows on click instead, which fits any number.
 */
export const MAX_PREVIEWS = 6;

/** How long after the cards open their thumbnails start to fade in. */
export const FADE_DELAY = 140;

/** How long a thumbnail takes to fade in. */
export const FADE_DURATION = 160;

/** Where a window's live thumbnail goes, in CSS pixels, and how visible it is. */
export interface PreviewRequest {
  window: number;
  x: number;
  y: number;
  width: number;
  height: number;
  opacity: number;
}

/** Whether resting on `item` shows previews: a running app with a few windows. */
export function hasPreviews(item: TaskbarItem): boolean {
  const count = item.app?.windows.length ?? 0;
  return count > 0 && count <= MAX_PREVIEWS;
}

/**
 * How visible thumbnails are `elapsed` milliseconds after their cards
 * opened. The window manager draws them over the island without its
 * animations, so they wait for the cards to settle, then ease in.
 */
export function fadeOpacity(elapsed: number, reduced = false): number {
  if (reduced) {
    return 1;
  }
  const t = (elapsed - FADE_DELAY) / FADE_DURATION;
  if (!(t > 0)) {
    return 0;
  }
  if (t >= 1) {
    return 1;
  }
  // Ease out, rounded so a settled fade stops sending changes.
  return Math.round((1 - (1 - t) ** 2) * 100) / 100;
}

/**
 * Keeps the live thumbnails in the island window on the frames `measure`
 * returns; an empty list removes them.
 *
 * The returned function schedules an update; bursts of calls cost at most
 * one measurement per frame, and nothing is sent unless something changed.
 * Does nothing outside Tauri, where the frames simply stay empty.
 */
export function trackPreviews(measure: () => PreviewRequest[]): () => void {
  if (!isTauri()) {
    return () => {};
  }

  let last = "[]";
  let frame = 0;

  const report = (): void => {
    frame = 0;
    const requests = measure();
    const key = JSON.stringify(requests);
    if (key === last) {
      return;
    }
    last = key;
    invoke("set_previews", { requests }).catch((err: unknown) => {
      last = "";
      console.error("set_previews failed", err);
    });
  };

  return (): void => {
    if (frame === 0) {
      frame = requestAnimationFrame(report);
    }
  };
}
