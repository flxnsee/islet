import type { ThemeParticles, ThemePayload } from "./theme";

/**
 * Development only: the built-in themes for the settings window in a
 * normal browser, and in `?demo`, `y` goes through the built-in themes, and
 * back to the island's own look, to try their styles and reactions in a
 * normal browser.
 */

interface Manifest {
  id: string;
  name: string;
  styles?: string;
  particles?: ThemeParticles;
  reactions?: ThemePayload["reactions"];
}

const THEMES = "../../themes";

const manifests = import.meta.glob<Manifest>("../../themes/*/theme.json", {
  eager: true,
  import: "default",
});
const stylesheets = import.meta.glob<string>("../../themes/*/*.css", {
  eager: true,
  import: "default",
  query: "?raw",
});
const files = import.meta.glob<string>("../../themes/*/assets/*", {
  eager: true,
  import: "default",
  query: "?inline",
});

/** The theme as Rust would send it, its files put in as `data:` URLs. */
function payload(manifest: Manifest): ThemePayload {
  const { id, name, styles, particles = null, reactions = {} } = manifest;
  const css = styles === undefined ? "" : (stylesheets[`${THEMES}/${id}/${styles}`] ?? "");
  return {
    id,
    name,
    styles: css.replace(/url\((assets\/[^)]+)\)/g, (whole, path: string) => {
      const url = files[`${THEMES}/${id}/${path}`];
      return url === undefined ? whole : `url("${url}")`;
    }),
    assets: {},
    particles,
    reactions,
  };
}

/** The built-in themes. */
export function demoThemes(): ThemePayload[] {
  return Object.values(manifests).map(payload);
}

/** The built-in theme `id`, or `null` for the island's own look. */
export function demoTheme(id: string | null): ThemePayload | null {
  return demoThemes().find((theme) => theme.id === id) ?? null;
}

export function startThemeDemo(apply: (theme: ThemePayload | null) => void): void {
  const looks = [null, ...demoThemes()];
  let worn = 0;
  window.addEventListener("keydown", (event) => {
    if (event.key === "y" && !(event.target instanceof HTMLInputElement)) {
      worn = (worn + 1) % looks.length;
      apply(looks[worn]);
    }
  });
}
