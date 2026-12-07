import { invoke, isTauri } from "@tauri-apps/api/core";

interface HitArea {
  x: number;
  y: number;
  width: number;
  height: number;
  radius: number;
}

function measure(el: HTMLElement): HitArea {
  const rect = el.getBoundingClientRect();
  const radius = Number.parseFloat(getComputedStyle(el).borderTopLeftRadius);
  return {
    x: rect.x,
    y: rect.y,
    width: rect.width,
    height: rect.height,
    radius: Number.isFinite(radius) ? radius : 0,
  };
}

/**
 * Keeps the window's clickable region in sync with `el`. Everything outside
 * it lets clicks through to the windows below.
 *
 * Size changes are picked up automatically. The returned function schedules
 * an update by hand, for changes a resize does not reveal, such as the
 * corner radius.
 */
export function trackHitArea(el: HTMLElement): () => void {
  if (!isTauri()) {
    return () => {};
  }

  let last = "";
  let frame = 0;

  const report = (): void => {
    frame = 0;
    const area = measure(el);
    const key = JSON.stringify(area);
    if (key === last) {
      return;
    }
    last = key;
    invoke("set_hit_area", { areas: [area] }).catch((err: unknown) => {
      last = "";
      console.error("set_hit_area failed", err);
    });
  };

  // Coalesce bursts of changes into at most one update per frame.
  const schedule = (): void => {
    if (frame === 0) {
      frame = requestAnimationFrame(report);
    }
  };

  new ResizeObserver(schedule).observe(el);
  window.addEventListener("resize", schedule);
  schedule();
  return schedule;
}
