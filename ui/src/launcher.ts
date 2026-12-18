import { invoke, isTauri } from "@tauri-apps/api/core";

/** An installed app, as Rust sends it, sorted by name. */
export interface InstalledApp {
  /** Key to start the app and load its icon with, such as `aumid:…`. */
  id: string;
  name: string;
}

/** The most results shown for a search. An empty search lists every app. */
export const MAX_RESULTS = 40;

/** How many of the most used apps an empty search lists first. */
export const MOST_USED = 5;

/** What the launcher remembers, as Rust sends it. */
export interface LauncherMemory {
  /** The apps pinned to the launcher's top, in the order the user chose. */
  pins: string[];
  /** The apps started from the launcher, the most used first. */
  used: string[];
  hidden: string[];
}

/** A change to what the launcher remembers. */
export type LauncherMemoryCommand =
  | { type: "setHidden"; apps: string[]; hidden: boolean }
  | { type: "launched"; app: string }
  | { type: "pin"; app: string; index?: number }
  | { type: "unpin"; app: string }
  | { type: "movePin"; app: string; index: number };

/** The most apps that can be pinned to the launcher, as Rust allows. */
export const MAX_LAUNCHER_PINS = 24;

/** How well a name matches a search, best first. */
export const enum Match {
  /** The whole name. */
  Exact,
  /** The start of the name. */
  Prefix,
  /** The start of a word in the name, for every word searched. */
  WordPrefix,
  /** The first letters of the name's words, as "vsc" for Visual Studio Code. */
  Initials,
  /** Anywhere in the name. */
  Contains,
  /** The searched letters in order, with others between. */
  Scattered,
}

/**
 * Lowercase, without accents, so "cafe" finds "Café". Arabic letters that
 * people often type in place of each other count as one: ة as ه and ى as
 * ي, and the tatweel ـ that only stretches a word is dropped.
 */
export function fold(text: string): string {
  return text
    .normalize("NFD")
    .replace(/[\p{M}\u0640]/gu, "")
    .replace(/\u0629/g, "\u0647")
    .replace(/\u0649/g, "\u064A")
    .toLowerCase();
}

/**
 * The words of an app's name, folded: split at spaces and punctuation, and
 * where a lowercase letter meets a capital, so "PowerShell" is two words.
 */
export function nameWords(name: string): string[] {
  return fold(name.replace(/(\p{Ll})(\p{Lu})/gu, "$1 $2"))
    .split(/[^\p{L}\p{N}]+/u)
    .filter((word) => word !== "");
}

/**
 * Whether the letters of `needle` appear in `haystack` in order, starting
 * at the start of a word, so "clc" finds "Calculator" but "code" does not
 * find "Microsoft Edge".
 */
function scattered(needle: string, haystack: string): boolean {
  const first = needle.charAt(0);
  for (let start = haystack.indexOf(first); start !== -1; start = haystack.indexOf(first, start + 1)) {
    if (start > 0 && /[\p{L}\p{N}]/u.test(haystack.charAt(start - 1))) {
      continue;
    }
    let at = start + first.length;
    let found = true;
    for (const letter of needle.slice(first.length)) {
      at = haystack.indexOf(letter, at);
      if (at === -1) {
        found = false;
        break;
      }
      at += letter.length;
    }
    if (found) {
      return true;
    }
  }
  return false;
}

/** How well `name` matches `query`, or `null` if it does not. */
export function matchName(name: string, query: string): Match | null {
  const q = fold(query).trim().replace(/\s+/g, " ");
  if (q === "") {
    return null;
  }
  const n = fold(name).trim();
  if (n === q) {
    return Match.Exact;
  }
  if (n.startsWith(q)) {
    return Match.Prefix;
  }
  const words = nameWords(name);
  const tokens = q.split(" ");
  if (tokens.every((token) => words.some((word) => word.startsWith(token)))) {
    return Match.WordPrefix;
  }
  const compact = q.replace(/ /g, "");
  if (compact.length >= 2 && words.map((word) => word.charAt(0)).join("").startsWith(compact)) {
    return Match.Initials;
  }
  if (n.includes(q)) {
    return Match.Contains;
  }
  if (compact.length >= 2 && scattered(compact, n)) {
    return Match.Scattered;
  }
  return null;
}

/**
 * The apps that match `query`, best first: by how well they match, then
 * the more used, as `used` ranks them, then shorter names first, as a
 * short name is more likely the one meant, then by name. An empty query
 * lists every app in the order given.
 */
export function searchApps(
  apps: readonly InstalledApp[],
  query: string,
  limit = MAX_RESULTS,
  used: readonly string[] = [],
): InstalledApp[] {
  if (query.trim() === "") {
    return [...apps];
  }
  const rank = new Map(used.map((id, i) => [id, i]));
  const rankOf = (app: InstalledApp): number => rank.get(app.id) ?? used.length;
  return apps
    .map((app) => ({ app, match: matchName(app.name, query) }))
    .filter((found): found is { app: InstalledApp; match: Match } => found.match !== null)
    .sort(
      (a, b) =>
        a.match - b.match ||
        rankOf(a.app) - rankOf(b.app) ||
        a.app.name.length - b.app.name.length ||
        a.app.name.localeCompare(b.app.name),
    )
    .slice(0, limit)
    .map((found) => found.app);
}

/** The installed apps among `ids`, in the order of `ids`. Apps no longer installed are left out. */
export function appsByIds(apps: readonly InstalledApp[], ids: readonly string[]): InstalledApp[] {
  const byId = new Map(apps.map((app) => [app.id, app]));
  return ids.flatMap((id) => byId.get(id) ?? []);
}

/**
 * Applies a change to the pins as Rust does, so the launcher can show it
 * at once. Starts are counted by Rust alone.
 */
export function applyPins(pins: readonly string[], command: LauncherMemoryCommand): string[] {
  const list = [...pins];
  if (command.type === "setHidden") return list;
  const from = list.indexOf(command.app);
  switch (command.type) {
    case "pin":
      if (from === -1 && list.length < MAX_LAUNCHER_PINS) {
        list.splice(Math.min(command.index ?? list.length, list.length), 0, command.app);
      }
      return list;
    case "unpin":
      return list.filter((id) => id !== command.app);
    case "movePin":
      if (from !== -1) {
        list.splice(from, 1);
        list.splice(Math.min(command.index, list.length), 0, command.app);
      }
      return list;
    case "launched":
      return list;
  }
}

/** Apply a batch without dropping IDs missing from the current catalogue. */
export function applyHidden(current: string[], apps: string[], hidden: boolean): string[] {
  const ids = new Set(current);
  for (const id of apps) {
    if (hidden) ids.add(id);
    else ids.delete(id);
  }
  return [...ids];
}

/** The selection after moving it by `delta` among `count` results, wrapping around. */
export function moveSelection(index: number, delta: number, count: number): number {
  if (count <= 0) {
    return -1;
  }
  return (((index + delta) % count) + count) % count;
}

/** What a key does in the launcher, besides typing. */
export type LauncherKey = "next" | "previous" | "launch" | "close";

/**
 * What a key does in the launcher, or `null` if it only types. While an
 * input method composes text, such as Japanese, its keys are its own:
 * Enter takes the text then, and starts nothing.
 */
export function launcherKey({
  key,
  isComposing,
}: Pick<KeyboardEvent, "key" | "isComposing">): LauncherKey | null {
  if (isComposing) {
    return null;
  }
  switch (key) {
    case "ArrowDown":
      return "next";
    case "ArrowUp":
      return "previous";
    case "Enter":
      return "launch";
    case "Escape":
      return "close";
    default:
      return null;
  }
}

/** What the launcher remembers outside Tauri, for `?demo` and the website. */
const pageMemory = { hidden: [] as string[], pins: [] as string[], counts: new Map<string, number>() };

function pageMemoryPayload(): LauncherMemory {
  const used = [...pageMemory.counts].sort((a, b) => b[1] - a[1]).map(([id]) => id);
  return { pins: [...pageMemory.pins], used, hidden: [...pageMemory.hidden] };
}

/** Asks Rust what the launcher remembers. Outside Tauri, the page keeps it until it reloads. */
export function loadLauncherMemory(): Promise<LauncherMemory> {
  if (!isTauri()) {
    return Promise.resolve(pageMemoryPayload());
  }
  return invoke<LauncherMemory>("launcher_memory");
}

/** Tells Rust to count a start or change the pins, and returns what it remembers now. */
export function rememberInLauncher(command: LauncherMemoryCommand): Promise<LauncherMemory> {
  if (!isTauri()) {
    if (command.type === "setHidden") {
      pageMemory.hidden = applyHidden(pageMemory.hidden, command.apps, command.hidden);
    } else if (command.type === "launched") {
      pageMemory.counts.set(command.app, (pageMemory.counts.get(command.app) ?? 0) + 1);
    } else {
      pageMemory.pins = applyPins(pageMemory.pins, command);
    }
    return Promise.resolve(pageMemoryPayload());
  }
  return invoke<LauncherMemory>("launcher_remember", { command });
}

/** Resolves only after the shell has accepted the launch. */
export async function launchFromLauncher(app: string, demo: () => void): Promise<void> {
  if (isTauri()) {
    await invoke("launcher_launch", { app });
  } else {
    demo();
  }
}

/** Asks Rust for the installed apps. Outside Tauri there are none. */
export function loadInstalledApps(): Promise<InstalledApp[]> {
  if (!isTauri()) {
    return Promise.resolve([]);
  }
  return invoke<InstalledApp[]>("launcher_apps");
}

/**
 * Lets the island take the keyboard (`focus`), or gives it back. With
 * `restore`, the window that was in front before comes back.
 */
export function setLauncherFocus(focus: boolean, restore = false): Promise<void> {
  if (!isTauri()) {
    return Promise.resolve();
  }
  return invoke("launcher_focus", { focus, restore });
}
