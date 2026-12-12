import { isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { element } from "./dom";
import { icon } from "./icons";
import type { Notification } from "./system";

/** How long a peek stays in the line, in milliseconds. */
export const PEEK_DURATION = 6000;

/** What a peek says: the title, and the first line of the text. */
export function peekWords(notification: Notification): { title: string; text: string } {
  const title = notification.title.trim() || notification.appName.trim();
  const text = notification.text.split("\n")[0]?.trim() ?? "";
  return { title, text: text === title ? "" : text };
}

/** A peek's face: the app's icon, or a bell, then its words. */
export function peekFace(notification: Notification): HTMLElement {
  const face = element("div", "pop-face peek opens");
  face.title = notification.appName;
  if (notification.image !== null) {
    const art = element("div", "app-art", face);
    const img = element("img", "", art);
    img.alt = "";
    img.src = notification.image;
  } else {
    face.innerHTML = icon("bell");
  }
  const { title, text } = peekWords(notification);
  element("b", "", face).textContent = title;
  if (text !== "") {
    element("span", "", face).textContent = text;
  }
  return face;
}

/** Calls `onPeek` with each new notification Windows shows a banner for. */
export async function watchPeeks(onPeek: (notification: Notification) => void): Promise<void> {
  if (!isTauri()) {
    return;
  }
  await listen<Notification>("notification-peek", (event) => onPeek(event.payload));
}
