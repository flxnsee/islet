/**
 * The colour of a song: the hue most of its album art is in, so the media
 * capsule can wear it. Only the hue is taken; how light and how strong the
 * capsule is stays the island's own, so its text always reads.
 */

/** Hue bins of 15 degrees. */
const BINS = 24;
/** A pixel is coloured, not grey, from this OKLCH chroma. */
const COLOURED = 0.04;
/** Below this share of coloured pixels the art counts as grey. */
const MIN_SHARE = 0.03;
/** The art is read at this size: enough for its colour, cheap to read. */
const SIZE = 24;

function linear(channel: number): number {
  const c = channel / 255;
  return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
}

/** An sRGB colour in OKLab, as its `a` and `b`. */
function oklabAB(r: number, g: number, b: number): [number, number] {
  const lr = linear(r);
  const lg = linear(g);
  const lb = linear(b);
  const l = Math.cbrt(0.4122214708 * lr + 0.5363325363 * lg + 0.0514459929 * lb);
  const m = Math.cbrt(0.2119034982 * lr + 0.6806995451 * lg + 0.1073969566 * lb);
  const s = Math.cbrt(0.0883024619 * lr + 0.2817188376 * lg + 0.6299787005 * lb);
  return [
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
}

/**
 * The OKLCH hue, in degrees, that most of the colour in `pixels` (RGBA,
 * as a canvas gives them) is in, or `null` if the image is all but grey.
 *
 * Vivid pixels count for more than dull ones, and the busiest run of three
 * neighbouring hue bins wins, so a red cover with a little blue stays red
 * instead of turning purple.
 */
export function dominantHue(pixels: ArrayLike<number>): number | null {
  const weight = new Array<number>(BINS).fill(0);
  const sumA = new Array<number>(BINS).fill(0);
  const sumB = new Array<number>(BINS).fill(0);
  let seen = 0;
  let coloured = 0;

  for (let i = 0; i + 3 < pixels.length; i += 4) {
    if ((pixels[i + 3] ?? 0) < 128) {
      continue;
    }
    seen++;
    const [a, b] = oklabAB(pixels[i] ?? 0, pixels[i + 1] ?? 0, pixels[i + 2] ?? 0);
    const chroma = Math.hypot(a, b);
    if (chroma < COLOURED) {
      continue;
    }
    coloured++;
    const hue = (Math.atan2(b, a) * 180) / Math.PI;
    const bin = Math.floor((((hue % 360) + 360) % 360) / (360 / BINS)) % BINS;
    const w = chroma * chroma;
    weight[bin] = (weight[bin] ?? 0) + w;
    // Summing a and b, not hues, averages across 0 and 360 correctly.
    sumA[bin] = (sumA[bin] ?? 0) + a * w;
    sumB[bin] = (sumB[bin] ?? 0) + b * w;
  }

  if (seen === 0 || coloured / seen < MIN_SHARE) {
    return null;
  }

  const around = (bin: number, values: number[]): number =>
    (values[(bin + BINS - 1) % BINS] ?? 0) + (values[bin] ?? 0) + (values[(bin + 1) % BINS] ?? 0);
  let best = 0;
  for (let bin = 1; bin < BINS; bin++) {
    if (around(bin, weight) > around(best, weight)) {
      best = bin;
    }
  }
  const hue = (Math.atan2(around(best, sumB), around(best, sumA)) * 180) / Math.PI;
  return Math.round((hue + 360) % 360);
}

let canvas: HTMLCanvasElement | null = null;

/** The hue of a loaded image, or `null` if it is grey or cannot be read. */
export function imageHue(img: HTMLImageElement): number | null {
  canvas ??= document.createElement("canvas");
  canvas.width = SIZE;
  canvas.height = SIZE;
  const context = canvas.getContext("2d", { willReadFrequently: true });
  if (context === null) {
    return null;
  }
  try {
    context.clearRect(0, 0, SIZE, SIZE);
    context.drawImage(img, 0, 0, SIZE, SIZE);
    return dominantHue(context.getImageData(0, 0, SIZE, SIZE).data);
  } catch {
    // An image from elsewhere cannot be read back; keep the usual colour.
    return null;
  }
}
