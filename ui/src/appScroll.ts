import { icon } from "./icons";

/** Keep the selected app in view without scrolling the entire overlay. */
export function revealOffset(left: number, width: number, start: number, size: number): number {
  if (start < left) return start;
  return Math.max(left, start + size - width);
}

/** The two page buttons occupy space only when the apps outgrow the strip. */
export function installAppScroll(row: HTMLElement, follow: () => void): void {
  const strip = row.parentElement;
  const prev = row.previousElementSibling;
  const next = row.nextElementSibling;
  if (!strip || !(prev instanceof HTMLButtonElement) || !(next instanceof HTMLButtonElement)) return;
  prev.innerHTML = icon("chevronLeft");
  next.innerHTML = icon("chevronRight");
  let selected: HTMLElement | null = null;
  let lastWidth = 0;
  let lastStart = -1;
  let lastSize = 0;

  const edges = (): void => {
    prev.disabled = row.scrollLeft < 1;
    next.disabled = row.scrollLeft + row.clientWidth >= row.scrollWidth - 1;
  };
  const layout = (): void => {
    const buttons = row.querySelectorAll<HTMLElement>(":scope > .app:not(.leaving)");
    const last = buttons[buttons.length - 1];
    const fits = !last || last.offsetLeft + last.offsetWidth <= strip.clientWidth;
    if (prev.hidden !== fits) prev.hidden = next.hidden = fits;
    const active = row.querySelector<HTMLElement>(".app.is-active:not(.leaving)");
    const start = active?.offsetLeft ?? -1;
    const width = row.clientWidth;
    const size = active?.offsetWidth ?? 0;
    if (active && (active !== selected || start !== lastStart || size !== lastSize || width !== lastWidth)) {
      row.scrollLeft = revealOffset(row.scrollLeft, width, start, size);
    }
    selected = active;
    lastStart = start;
    lastSize = size;
    lastWidth = width;
    edges();
  };
  const page = (direction: number): void => {
    row.scrollLeft += direction * Math.max(36, row.clientWidth - 36);
  };
  prev.addEventListener("click", () => page(-1));
  next.addEventListener("click", () => page(1));
  row.addEventListener("wheel", (event) => {
    if (event.ctrlKey || !event.deltaY || event.deltaX || row.scrollWidth <= row.clientWidth) return;
    event.preventDefault();
    row.scrollLeft += event.deltaY * (event.deltaMode === 0 ? 1 : 36);
  }, { passive: false });
  row.addEventListener("scroll", () => {
    edges();
    follow();
  });
  // Icons spring from zero width independently of the strip. Measure after
  // each change, outside observer delivery so changing the buttons is safe.
  let frame = 0;
  const schedule = (): void => {
    if (frame) return;
    frame = requestAnimationFrame(() => {
      frame = 0;
      layout();
    });
  };
  const resize = new ResizeObserver(schedule);
  resize.observe(strip);
  resize.observe(row);
  new MutationObserver((records) => {
    for (const record of records) {
      if (record.target !== row) continue;
      for (const added of record.addedNodes) {
        if (added instanceof HTMLElement) resize.observe(added);
      }
      for (const removed of record.removedNodes) {
        if (removed instanceof HTMLElement && removed.parentElement !== row) resize.unobserve(removed);
      }
    }
    schedule();
  }).observe(row, { childList: true, subtree: true, attributes: true, attributeFilter: ["class"] });
}
