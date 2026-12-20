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
  power: '<path d="M12 3.5v8M7 6.5a7.5 7.5 0 1 0 10 0"/>',
  download: '<path d="M12 4v10.5M7.5 10l4.5 4.5 4.5-4.5M5.5 19.5h13"/>',
  sparkle: '<path d="M12 4l1.8 5.2L19 11l-5.2 1.8L12 18l-1.8-5.2L5 11l5.2-1.8z"/>',
  bolt: '<path d="M13 3L6 13h5l-1 8 7-10h-5z"/>',
  mic: '<rect x="9" y="3.5" width="6" height="11" rx="3"/><path d="M6 11.5a6 6 0 0 0 12 0M12 17.5V21"/>',
  camera: '<rect x="3" y="7" width="13" height="10" rx="3"/><path d="M16 11l5-3v8l-5-3z"/>',
  speaker: '<path d="M4 9.5h3.5L12 5.5v13l-4.5-4H4z"/>',
  island: '<rect x="3" y="8" width="18" height="8" rx="4"/><path d="M8 12h.01M12 12h5"/>',
  info: '<circle cx="12" cy="12" r="8.5"/><path d="M12 11.5V16M12 8h.01"/>',
  start:
    '<rect x="4.5" y="4.5" width="6.5" height="6.5" rx="2"/><rect x="13" y="4.5" width="6.5" height="6.5" rx="2"/><rect x="4.5" y="13" width="6.5" height="6.5" rx="2"/><rect x="13" y="13" width="6.5" height="6.5" rx="2"/>',
  search: '<circle cx="10.5" cy="10.5" r="6"/><path d="M15 15l5 5"/>',
  sliders:
    '<path d="M4.5 8h8.5M17 8h2.5M4.5 16h2.5M11 16h8.5"/><circle cx="15" cy="8" r="2"/><circle cx="9" cy="16" r="2"/>',
  gear: '<path d="M10.0 5.4L10.6 2.9L13.4 2.9L14.0 5.4L15.3 5.9L17.4 4.6L19.4 6.6L18.1 8.7L18.6 10.0L21.1 10.6L21.1 13.4L18.6 14.0L18.1 15.3L19.4 17.4L17.4 19.4L15.3 18.1L14.0 18.6L13.4 21.1L10.6 21.1L10.0 18.6L8.7 18.1L6.6 19.4L4.6 17.4L5.9 15.3L5.4 14.0L2.9 13.4L2.9 10.6L5.4 10.0L5.9 8.7L4.6 6.6L6.6 4.6L8.7 5.9z"/><circle cx="12" cy="12" r="2.8"/>',
  lyrics: '<path d="M4.5 7h9M4.5 11h7M4.5 15h4.5"/><circle cx="16" cy="17" r="2"/><path d="M18 17V9.5l2.5-1"/>',
  music: '<path d="M9 17.5V6l10-2v11.5"/><circle cx="6.5" cy="17.5" r="2.5"/><circle cx="16.5" cy="15.5" r="2.5"/>',
  globe: '<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.5c5 5 5 12 0 17M12 3.5c-5 5-5 12 0 17"/>',
  display: '<rect x="3.5" y="4.5" width="17" height="11" rx="2.5"/><path d="M9 19.5h6M12 15.5v4"/>',
  chevronUp: '<path d="M7 14.5l5-5 5 5"/>',
  chevronLeft: '<path d="M14.5 7l-5 5 5 5"/>',
  chevronRight: '<path d="M9.5 7l5 5-5 5"/>',
  bluetooth: '<path d="M7 7.5l10 9-5 4v-17l5 4-10 9"/>',
  lock: '<rect x="5.5" y="11" width="13" height="9" rx="2.5"/><path d="M8.5 11V8a3.5 3.5 0 0 1 7 0v3"/>',
  moon: '<path d="M19 14.5A7.5 7.5 0 0 1 9.5 5a7.5 7.5 0 1 0 9.5 9.5z"/>',
  restart: '<path d="M18.5 8.5A7.5 7.5 0 1 0 19.5 13M19 4.5V9h-4.5"/>',
  views:
    '<rect x="3.5" y="6" width="10" height="12" rx="2.5"/><path d="M17 7.5h1a2.5 2.5 0 0 1 2.5 2.5v4a2.5 2.5 0 0 1-2.5 2.5h-1"/>',
  folder: '<path d="M4 8a2 2 0 0 1 2-2h3.5l2 2H18a2 2 0 0 1 2 2v6.5a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2z"/>',
  pulse: '<path d="M3.5 12.5h4l2.5-6 4 11 2.5-5h4"/>',
  file: '<path d="M7 4h6.5L18 8.5V18a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z"/>',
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

/** Which network glyph to draw. */
export type NetworkGlyph = "wifi" | "cellular" | "wired" | "offline";

/**
 * The network: Wi-Fi arcs or cellular bars lit up to `level` (0 to 3), a
 * screen for a wired connection, or crossed-out arcs when offline. Faded
 * when the connection does not reach the internet.
 */
export function networkIcon(glyph: NetworkGlyph, level: number, limited: boolean): string {
  const tone = limited ? "net-glyph is-limited" : "net-glyph";
  const lit = (on: boolean): string => (on ? "" : ' class="dim"');
  let shapes: string;
  switch (glyph) {
    case "wired":
      shapes = PATHS.display;
      break;
    case "cellular":
      shapes = [5, 9, 13]
        .map(
          (height, i) =>
            `<rect${lit(i < level)} x="${4.5 + i * 5.5}" y="${19 - height}" width="3.5" height="${height}" rx="1.2" fill="currentColor" stroke="none"/>`,
        )
        .join("");
      break;
    case "wifi":
    case "offline": {
      const arcs = [
        "M8.5 15.5a5 5 0 0 1 7 0",
        "M5.6 12.6a9 9 0 0 1 12.8 0",
        "M2.8 9.8a13 13 0 0 1 18.4 0",
      ];
      const on = glyph === "wifi";
      shapes =
        '<circle cx="12" cy="19" r="1.4" fill="currentColor" stroke="none"/>' +
        arcs.map((d, i) => `<path${lit(on && i < level)} d="${d}"/>`).join("") +
        (on ? "" : '<path d="M4 4l16 16"/>');
      break;
    }
  }
  return `<svg class="i ${tone}" viewBox="0 0 24 24" aria-hidden="true">${shapes}</svg>`;
}
