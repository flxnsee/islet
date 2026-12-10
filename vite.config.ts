import { defineConfig } from "vite";

// Tauri expects a fixed dev server port and serves the built files from ui/dist.
export default defineConfig({
  root: "ui",
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/crates/**", "**/target/**"] },
  },
  build: {
    outDir: "dist",
    emptyOutDir: true,
    target: "es2022",
    // The island, and the settings window.
    rolldownOptions: { input: { index: "ui/index.html", settings: "ui/settings.html" } },
  },
});
