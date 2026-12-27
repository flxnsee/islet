import { invoke, isTauri } from "@tauri-apps/api/core";
import type { IslandSize } from "./settings";

/** How much Rust zooms the page for each size, as in `layout.rs`. */
export const SIZE_ZOOM: Record<IslandSize, number> = { small: 0.85, normal: 1, large: 1.2 };

/** The window's full height in `tauri.conf.json`. */
const FULL_HEIGHT = 640;

/**
 * How tall the page is with a panel open, on a screen with `available`
 * pixels. Zooming the page leaves the screen's own pixels as they are.
 */
export function panelRoom(available: number, zoom: number): number {
  return Math.min(FULL_HEIGHT, Math.floor((available || FULL_HEIGHT) / zoom));
}

/** A rounded rectangle in CSS pixels relative to the viewport. */
export interface HitShape {
  x: number;
  y: number;
  width: number;
  height: number;
  radius: number;
}

/** The same edge the host is anchored to in CSS. */
export function atBottom(): boolean {
  return document.documentElement.dataset.edge === "bottom";
}

/** Distance inward from the selected edge. This stays constant when
 * the native window grows from compact to full height around a panel. */
export function edgeShape(shape: HitShape, bottom: boolean, viewport: number): HitShape {
  return bottom ? { ...shape, y: viewport - shape.y - shape.height } : shape;
}

/** Extra room around a shape, so its shadow is drawn and not clipped. */
export interface Margin {
  x: number;
  top: number;
  bottom: number;
}

/**
 * Where `el` sits once its animations settle: the layout box, ignoring
 * transforms such as a dropdown scaling in. Elements placed with a
 * transform, like the tooltip, should use their bounding rect instead.
 */
export function layoutRect(el: HTMLElement): { x: number; y: number; width: number; height: number } {
  let x = 0;
  let y = 0;
  for (let node: Element | null = el; node instanceof HTMLElement; node = node.offsetParent) {
    x += node.offsetLeft;
    y += node.offsetTop;
  }
  return { x, y, width: el.offsetWidth, height: el.offsetHeight };
}

/** `rect` grown by `margin`, with the radius grown to match. */
export function withMargin(
  rect: { x: number; y: number; width: number; height: number },
  radius: number,
  margin: Margin,
): HitShape {
  return {
    x: rect.x - margin.x,
    y: rect.y - margin.top,
    width: rect.width + 2 * margin.x,
    height: rect.height + margin.top + margin.bottom,
    radius: radius + margin.x,
  };
}

/**
 * Keeps the window's clickable and visible region in sync with the shapes
 * `measure` returns. Everything outside them lets clicks through to the
 * windows below.
 *
 * The returned function schedules an update; bursts of calls cost at most
 * one measurement per frame, and nothing is sent unless the shapes changed.
 *
 * @param zoom how much the page is zoomed.
 */
export function trackHitArea(measure: () => HitShape[], zoom: () => number): () => void {
  if (!isTauri()) {
    return () => {};
  }

  // Measure a panel against the full height in tauri.conf.json even
  // before its first hit area expands the compact native window.
  // A high DPI display can be shorter than that, more so with a large island. Keep the
  // top of an upward-opening launcher (including search) reachable.
  const fitPanels = (): void => {
    const height = panelRoom(window.screen.availHeight, zoom());
    document.documentElement.style.setProperty("--island-height", `${height}px`);
  };
  fitPanels();

  let last = "";
  let frame = 0;

  const report = (): void => {
    frame = 0;
    fitPanels();
    const areas = measure();
    const key = JSON.stringify(areas);
    if (key === last) {
      return;
    }
    last = key;
    invoke("set_hit_area", { areas }).catch((err: unknown) => {
      last = "";
      console.error("set_hit_area failed", err);
    });
  };

  const schedule = (): void => {
    if (frame === 0) {
      frame = requestAnimationFrame(report);
    }
  };

  window.addEventListener("resize", schedule);
  schedule();
  return schedule;
}
