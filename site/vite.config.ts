import { type Plugin, defineConfig, loadEnv } from "vite";

const LATEST = "https://github.com/flxnsee/islet/releases/latest";

/**
 * Points the download buttons at the installer itself. Its name has the
 * version in it, so the workflow that publishes the site looks it up and
 * passes it in `ISLET_SETUP_URL`. Without it they open the latest release.
 */
function directDownload(setup: string | undefined): Plugin {
  return {
    name: "direct-download",
    transformIndexHtml: (html) => (setup ? html.replaceAll(`href="${LATEST}"`, `href="${setup}"`) : html),
  };
}

/**
 * The page is always light, and so are the island and the themes on it: their
 * rules for dark mode never apply here. The app itself follows Windows.
 */
function alwaysLight(): Plugin {
  const light = (code: string): string => code.replace(/\(prefers-color-scheme:\s*dark\)/g, "not all");
  return {
    name: "always-light",
    enforce: "post",
    // While developing, as each file is served.
    transform: { filter: { code: "prefers-color-scheme" }, handler: (code) => ({ code: light(code), map: null }) },
    // Stylesheets are put together after that.
    generateBundle(_, bundle) {
      for (const file of Object.values(bundle)) {
        if (file.type === "asset" && file.fileName.endsWith(".css")) {
          file.source = light(String(file.source));
        }
      }
    },
  };
}

/**
 * The website. `npm run site` serves it, `npm run site:build` builds it into
 * `site/dist`, and `.github/workflows/pages.yml` publishes it from `main`.
 */
export default defineConfig(({ mode }) => ({
  root: "site",
  // It lives at /islet/ on GitHub Pages, and would work anywhere else.
  base: "./",
  plugins: [alwaysLight(), directDownload(loadEnv(mode, "site", "ISLET_").ISLET_SETUP_URL)],
  server: {
    port: 1430,
    strictPort: true,
    // The island comes from ui/, and the seasons from themes/.
    fs: { allow: [".."] },
  },
  preview: { port: 1430, strictPort: true },
  build: {
    outDir: "dist",
    emptyOutDir: true,
    target: "es2022",
  },
}));
