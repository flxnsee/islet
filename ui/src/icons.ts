/**
 * The island's own icons: thin rounded strokes on a 24 px grid that take
 * the colour of the text around them. App icons come from the apps.
 */
const PATHS = {
  play: '<path d="M8 5.8v12.4a.8.8 0 0 0 1.2.7l10-6.2a.8.8 0 0 0 0-1.4l-10-6.2a.8.8 0 0 0-1.2.7z" fill="currentColor" stroke="none"/>',
  pause:
    '<rect x="6.5" y="5" width="4" height="14" rx="1.5" fill="currentColor" stroke="none"/><rect x="13.5" y="5" width="4" height="14" rx="1.5" fill="currentColor" stroke="none"/>',
  previous: '<path d="M6 6v12M18 7l-8 5 8 5z"/>',
  next: '<path d="M18 6v12M6 7l8 5-8 5z"/>',
  skip: '<path d="M5 7l7 5-7 5zM13 7l7 5-7 5z"/>',
  stop: '<rect x="7" y="7" width="10" height="10" rx="2.5"/>',
  close: '<path d="M7 7l10 10M17 7L7 17"/>',
  minimize: '<path d="M6 12h12"/>',
  restore: '<rect x="6" y="6" width="12" height="12" rx="3"/>',
  plus: '<path d="M12 6v12M6 12h12"/>',
  pin: '<path d="M9 4h6l-1 5 3 3v2H7v-2l3-3zM12 14v6"/>',
  unpin: '<path d="M9 4h6l-1 5 3 3v2H7v-2l3-3zM12 14v6M4 4l16 16"/>',
  bell: '<path d="M6 16V11a6 6 0 0 1 12 0v5l1.5 2h-15zM10 20.5a2 2 0 0 0 4 0"/>',
  bolt: '<path d="M13 3L6 13h5l-1 8 7-10h-5z"/>',
  mic: '<rect x="9" y="3.5" width="6" height="11" rx="3"/><path d="M6 11.5a6 6 0 0 0 12 0M12 17.5V21"/>',
  camera: '<rect x="3" y="7" width="13" height="10" rx="3"/><path d="M16 11l5-3v8l-5-3z"/>',
  speaker: '<path d="M4 9.5h3.5L12 5.5v13l-4.5-4H4z"/>',
  start:
    '<rect x="4.5" y="4.5" width="6.5" height="6.5" rx="2"/><rect x="13" y="4.5" width="6.5" height="6.5" rx="2"/><rect x="4.5" y="13" width="6.5" height="6.5" rx="2"/><rect x="13" y="13" width="6.5" height="6.5" rx="2"/>',
  search: '<circle cx="10.5" cy="10.5" r="6"/><path d="M15 15l5 5"/>',
  sun: '<circle cx="12" cy="12" r="4"/><path d="M12 3v1.5M12 19.5V21M3 12h1.5M19.5 12H21M5.6 5.6l1.1 1.1M17.3 17.3l1.1 1.1M5.6 18.4l1.1-1.1M17.3 6.7l1.1-1.1"/>',
} as const;

export type IconName = keyof typeof PATHS;

/** An icon as SVG markup, with `extra` shapes drawn on top. Sized by CSS. */
export function icon(name: IconName, extra = ""): string {
  return `<svg class="i" viewBox="0 0 24 24" aria-hidden="true">${PATHS[name]}${extra}</svg>`;
}

/** Sound waves next to the speaker, from none to three. */
export function volumeIcon(waves: number, muted: boolean): string {
  const arcs = [
    '<path d="M15.5 9.5a3.5 3.5 0 0 1 0 5"/>',
    '<path d="M17.8 7.2a7 7 0 0 1 0 9.6"/>',
    '<path d="M20 5a10 10 0 0 1 0 14"/>',
  ];
  const extra = muted ? '<path d="M15.5 9.5l5 5M20.5 9.5l-5 5"/>' : arcs.slice(0, waves).join("");
  return icon("speaker", extra);
}

/** A small battery, filled to `percent`, green while charging and rose when low. */
export function batteryIcon(percent: number, charging: boolean, low: boolean): string {
  const width = Math.max(1.5, (12.5 * Math.min(Math.max(percent, 0), 100)) / 100);
  const tone = charging ? "is-charging" : low ? "is-low" : "";
  return (
    `<svg class="i battery-glyph ${tone}" viewBox="0 0 26 24" aria-hidden="true">` +
    '<rect x="2" y="7" width="18" height="10" rx="3.2"/><path d="M22.5 10.5v3"/>' +
    `<rect class="battery-fill" x="4.6" y="9.6" width="${width.toFixed(2)}" height="4.8" rx="1.4" stroke="none"/></svg>`
  );
}
