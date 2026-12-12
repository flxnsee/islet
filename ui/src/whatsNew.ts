import { invoke, isTauri } from "@tauri-apps/api/core";
import { element } from "./dom";
import { icon } from "./icons";

/** How long "Updated to" stays in the line, in milliseconds. */
export const WHATS_NEW_DURATION = 10_000;

/** The face of the "Updated to" popup. */
export function whatsNewFace(version: string): HTMLElement {
  const face = element("div", "pop-face opens");
  face.innerHTML = icon("sparkle");
  element("b", "", face).textContent = `Updated to ${version}`;
  element("span", "", face).textContent = "See what's new";
  return face;
}

/** The version this start should say "Updated to" for, once, if any. */
export async function loadWhatsNew(): Promise<string | null> {
  return isTauri() ? invoke<string | null>("whats_new") : null;
}

/** Opens the release notes of `version` in the browser. */
export function openReleaseNotes(version: string): void {
  if (!isTauri()) {
    return;
  }
  invoke("open_release_notes", { version }).catch((err: unknown) => {
    console.error("failed to open the release notes", err);
  });
}
