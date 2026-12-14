import { fileURLToPath } from "node:url";
import { type Plugin, defineConfig } from "vite";

/**
 * Builds the landing page prototype into one file, `docs/design/landing.html`,
 * that opens with a double click:
 *
 *     npx vite build --config docs/design/landing/vite.config.ts
 */
function oneFile(): Plugin {
  return {
    name: "one-file",
    enforce: "post",
    generateBundle(_, bundle) {
      const page = bundle["landing.html"];
      if (page?.type !== "asset") {
        return;
      }
      let html = String(page.source);
      for (const [name, file] of Object.entries(bundle)) {
        if (file.type === "chunk") {
          const tag = new RegExp(`<script[^>]*src="[^"]*${file.fileName}"[^>]*></script>`);
          const code = file.code.replaceAll("</script", "<\\/script");
          html = html.replace(tag, "");
          html = html.replace("</body>", () => `<script type="module">${code}</script>\n</body>`);
          delete bundle[name];
        } else if (name.endsWith(".css")) {
          const tag = new RegExp(`<link[^>]*href="[^"]*${file.fileName}"[^>]*>`);
          html = html.replace(tag, () => `<style>${String(file.source)}</style>`);
          delete bundle[name];
        }
      }
      // The page is always light, and so are the island and the themes on it.
      page.source = html.replace(/\(prefers-color-scheme:\s*dark\)/g, "not all");
    },
  };
}

const here = fileURLToPath(new URL(".", import.meta.url));

export default defineConfig({
  root: here,
  base: "./",
  plugins: [oneFile()],
  build: {
    outDir: "..",
    // The other prototypes live there too.
    emptyOutDir: false,
    target: "es2022",
    assetsInlineLimit: 10_000_000,
    modulePreload: false,
    rolldownOptions: { input: `${here}landing.html` },
  },
});
