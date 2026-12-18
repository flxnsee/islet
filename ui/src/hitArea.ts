import { invoke, isTauri } from "@tauri-apps/api/core";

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
 */
export function trackHitArea(measure: () => HitShape[]): () => void {
  if (!isTauri()) {
    return () => {};
  }

  // Measure a panel against the full height in tauri.conf.json even
  // before its first hit area expands the compact native window.
  // A high DPI display can be shorter than 640 CSS pixels. Keep the
  // top of an upward-opening launcher (including search) reachable.
  const fitPanels = (): void => {
    const height = Math.min(640, window.screen.availHeight || 640);
    document.documentElement.style.setProperty("--island-height", `${height}px`);
  };
  fitPanels();

  let last = "";
  let frame = 0;

  const report = (): void => {
    frame = 0;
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

  window.addEventListener("resize", () => {
    fitPanels();
    schedule();
  });
  schedule();
  return schedule;
}
