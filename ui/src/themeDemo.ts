import type { ThemePayload } from "./theme";

/**
 * Development only: in `?demo`, `y` puts on a frosty stand-in theme, or
 * takes it off, to try theme styles and reactions in a normal browser.
 * It glows while media plays.
 */
const FROST: ThemePayload = {
  id: "frost",
  name: "Frost",
  styles: `
    :root {
      --surface: #f3f8fd;
      --surface-2: #e4eef8;
      --glide: #d8e9f8;
      --ink: #26405a;
      --accent: #5d9bd6;
    }
    @media (prefers-color-scheme: dark) {
      :root { --surface: #1d2a3a; --surface-2: #26364a; --glide: #2f4660; --ink: #e6f0fa; }
    }
    .line { outline: 1px solid color-mix(in oklab, var(--accent) 35%, transparent); }
    [data-reactions~="glow"] .line {
      outline-color: var(--accent);
      box-shadow: 0 0 12px -2px var(--accent);
    }
  `,
  assets: {},
  particles: { type: "snow", density: 0.4 },
  reactions: { mediaPlaying: "glow" },
};

export function startThemeDemo(apply: (theme: ThemePayload | null) => void): void {
  let on = false;
  window.addEventListener("keydown", (event) => {
    if (event.key === "y" && !(event.target instanceof HTMLInputElement)) {
      on = !on;
      apply(on ? FROST : null);
    }
  });
}
