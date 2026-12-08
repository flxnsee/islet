import { invoke, isTauri } from "@tauri-apps/api/core";

/** Quits Islet. Rust puts the native taskbar back on the way out. */
export function quitIsland(): void {
  if (!isTauri()) {
    return;
  }
  invoke("quit").catch((err: unknown) => {
    console.error("quit failed", err);
  });
}
