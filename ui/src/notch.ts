/**
 * The notch dividers: each `.sep` in the line bites two semicircles out of
 * its top and bottom edges. The bites are a CSS mask on the line, rebuilt
 * whenever the dividers move, and they grow and shrink with a divider as
 * it springs in and out.
 */

/** Radius of a bite, in CSS pixels. */
const BITE = 5;

/** Width of a divider at rest; a narrower one is on its way in or out. */
const DIVIDER_WIDTH = 14;

/** Rebuilds the bites in `line` for where its dividers are now. */
export function updateNotches(line: HTMLElement): void {
  const box = line.getBoundingClientRect();
  if (box.width === 0) {
    return;
  }
  // Rects are on screen; the mask is in the line's own space, which differs
  // while the line itself is scaled, as in its entrance.
  const scale = line.offsetWidth / box.width;
  const layers: string[] = [];
  for (const sep of line.querySelectorAll<HTMLElement>(".sep")) {
    const rect = sep.getBoundingClientRect();
    if (sep.parentElement?.classList.contains("row")) {
      const clip = sep.parentElement.getBoundingClientRect();
      if (rect.left < clip.left || rect.right > clip.right) continue;
    }
    const width = rect.width * scale;
    if (width < 0.5) {
      continue;
    }
    const x = ((rect.left + rect.width / 2 - box.left) * scale).toFixed(2);
    const radius = (BITE * Math.min(1, width / DIVIDER_WIDTH)).toFixed(2);
    for (const y of ["0", "100%"]) {
      layers.push(
        `radial-gradient(circle ${radius}px at ${x}px ${y}, #0000 calc(100% - 0.6px), #000)`,
      );
    }
  }
  const mask = layers.join(", ");
  if (line.style.maskImage !== mask) {
    line.style.maskImage = mask;
    line.style.maskComposite = "intersect";
  }
}
