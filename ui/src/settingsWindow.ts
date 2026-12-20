import { invoke, isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { AutostartModel, autostartCalls } from "./autostart";
import { type IconName, batteryIcon, icon, networkIcon } from "./icons";
import { animate, installEasings, pop } from "./motion";
import {
  type Settings,
  type SettingsChange,
  SettingsModel,
  type ShowItem,
  changeSettings,
  followsSeasons,
  watchSettings,
} from "./settings";
import { NO_SHORTCUT, applyShortcutPayload, shortcutHint, watchShortcut } from "./shortcut";
import { type ThemePayload, ThemeView, loadTheme, watchDay } from "./theme";
import { themePreview } from "./themePreview";
import {
  NO_UPDATE,
  type UpdatePayload,
  applyUpdatePayload,
  runUpdate,
  settingsLine,
  watchUpdate,
} from "./update";

/** The settings window. Every change takes effect at once. */

/** A theme to choose from, as Rust sends it. */
interface ThemeChoice {
  id: string;
  name: string;
  styles: string;
}

/** Radius of the bites beside each perforation, in CSS pixels. */
const BITE = 7;

/** Room around the sheet for its shadow: the padding of `.window`. */
const ROOM = 32;

/** What the line can show, in an order that fills the rows of capsules. */
const CHIPS: { item: ShowItem; label: string; tint: string; glyph: string }[] = [
  { item: "media", label: "Media", tint: "peach", glyph: icon("music") },
  { item: "battery", label: "Battery", tint: "mint", glyph: batteryIcon(70, false, false) },
  { item: "language", label: "Language", tint: "butter", glyph: icon("globe") },
  { item: "levels", label: "Volume and brightness", tint: "sky", glyph: icon("sun") },
  { item: "hiddenIcons", label: "Hidden icons", tint: "rose", glyph: icon("chevronUp") },
  { item: "status", label: "Network and sound", tint: "lilac", glyph: networkIcon("wifi", 3, false) },
  { item: "privacy", label: "Camera and mic", tint: "apricot", glyph: icon("camera") },
  { item: "notifications", label: "Notifications", tint: "sky", glyph: icon("bell") },
];

function byId(id: string): HTMLElement {
  const el = document.getElementById(id);
  if (el === null) {
    throw new Error(`#${id} is missing from settings.html`);
  }
  return el;
}

function setChecked(el: HTMLElement, on: boolean): void {
  el.setAttribute("aria-checked", String(on));
}

/**
 * Keeps the bites in the sheet's edges beside its perforations. They are a
 * mask on the sheet, which stays put while what is in it scrolls.
 */
function trackTears(sheet: HTMLElement): void {
  const update = (): void => {
    const layers: string[] = [];
    for (const tear of sheet.querySelectorAll<HTMLElement>(".tear")) {
      const y = tear.offsetTop + tear.offsetHeight / 2 - sheet.scrollTop;
      for (const x of ["0", "100%"]) {
        layers.push(
          `radial-gradient(circle ${BITE}px at ${x} ${y}px, #0000 calc(100% - 0.6px), #000)`,
        );
      }
    }
    sheet.style.maskImage = layers.join(", ");
    sheet.style.maskComposite = "intersect";
  };
  sheet.addEventListener("scroll", update, { passive: true });
  const resizes = new ResizeObserver(update);
  resizes.observe(sheet);
  resizes.observe(byId("parts"));
}

/**
 * Makes `box` one stop for the Tab key, with the arrow keys moving between
 * its radio buttons, as radio buttons do.
 */
function radioGroup(box: HTMLElement): { select: (value: string) => void } {
  const radios = (): HTMLElement[] => [...box.querySelectorAll<HTMLElement>('[role="radio"]')];
  box.addEventListener("keydown", (event) => {
    const step = { ArrowLeft: -1, ArrowUp: -1, ArrowRight: 1, ArrowDown: 1 }[event.key];
    const all = radios();
    const at = all.findIndex((radio) => radio === document.activeElement);
    if (step === undefined || at < 0) {
      return;
    }
    event.preventDefault();
    const next = all[(at + step + all.length) % all.length];
    next?.focus();
    next?.click();
  });
  return {
    select(value) {
      const all = radios();
      const chosen = all.find((radio) => radio.dataset.value === value) ?? all[0];
      for (const radio of all) {
        setChecked(radio, radio === chosen && radio.dataset.value === value);
        radio.tabIndex = radio === chosen ? 0 : -1;
      }
    },
  };
}

installEasings();
document.querySelectorAll<HTMLElement>("[data-icon]").forEach((el) => {
  el.innerHTML = icon(el.dataset.icon as IconName);
});

const sheet = byId("sheet");
const parts = byId("parts");
const screenBox = byId("screen");
const screenIsland = byId("screen-island");
const themesBox = byId("themes");
const addTheme = byId("add-theme");
const themeView = new ThemeView();
const edgeBox = byId("edge");
const edgeRadios = radioGroup(edgeBox);
const placeRadios = radioGroup(screenBox);
const themeRadios = radioGroup(themesBox);

/** The value of the island's own look among the themes, which no theme's id can be. */
const OWN = "";

let day = "";
let shownTheme = "";
let choices: ThemeChoice[] | null = null;
let findTheme: (settings: Settings) => Promise<ThemePayload | null> = () => loadTheme(day);
let findThemes: () => Promise<ThemeChoice[]> = async () =>
  isTauri() ? invoke<ThemeChoice[]>("theme_list") : [];

const model = new SettingsModel(changeSettings, render);

function change(next: SettingsChange): void {
  void model.change(next);
}

/* ---------- Place ---------- */

for (const option of edgeBox.querySelectorAll("button")) {
  option.addEventListener("click", () => {
    const edge = option.dataset.value;
    if (edge === "top" || edge === "bottom") change({ type: "edge", edge });
  });
}

for (const spot of screenBox.querySelectorAll<HTMLElement>(".spot")) {
  spot.addEventListener("click", () => {
    const place = spot.dataset.value;
    if (place === "left" || place === "center" || place === "right") {
      change({ type: "place", place });
    }
  });
}

/* ---------- Theme ---------- */

byId("seasons").addEventListener("click", () => {
  // Without the seasons, the island keeps the look it has now.
  const on = !followsSeasons(model.current.theme);
  change({ type: "theme", id: on ? null : (themeView.current?.id ?? null), auto: on });
});

addTheme.addEventListener("click", () => {
  if (isTauri()) {
    invoke("open_themes_folder").catch((err: unknown) => {
      console.error("failed to open the themes folder", err);
    });
  }
});

/** Fills in the themes to choose from, the island's own look first. */
function renderThemes(list: ThemeChoice[]): void {
  if (JSON.stringify(list) === JSON.stringify(choices)) {
    return;
  }
  choices = list;
  themesBox.querySelectorAll('[role="radio"]').forEach((el) => el.remove());
  for (const theme of [{ id: OWN, name: "Islet", styles: "" }, ...list]) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "theme";
    button.setAttribute("role", "radio");
    button.dataset.value = theme.id;
    const pic = document.createElement("span");
    pic.className = "pic";
    pic.append(themePreview(theme.styles));
    const name = document.createElement("span");
    name.className = "name";
    name.textContent = theme.name;
    button.append(pic, name);
    button.addEventListener("click", () => {
      change({ type: "theme", id: theme.id === OWN ? null : theme.id, auto: false });
    });
    addTheme.before(button);
  }
  themeRadios.select(themeView.current?.id ?? OWN);
}

function loadThemes(): Promise<void> {
  return findThemes()
    .then(renderThemes)
    .catch((err: unknown) => {
      console.error("failed to list the themes", err);
    });
}

/** Only the answer to the latest request counts. */
let themeRequest = 0;

function wearTheme(settings: Settings): Promise<void> {
  const request = ++themeRequest;
  return findTheme(settings)
    .then((theme) => {
      if (request !== themeRequest) {
        return;
      }
      themeView.apply(theme);
      screenIsland.replaceChildren(themePreview(theme?.styles ?? ""));
      themeRadios.select(theme?.id ?? OWN);
    })
    .catch((err: unknown) => {
      console.error("failed to load the theme", err);
    });
}

/* ---------- In the line ---------- */

const chips = CHIPS.map(({ item, label, tint, glyph }) => {
  const chip = document.createElement("button");
  chip.type = "button";
  chip.className = "chip";
  chip.dataset.tint = tint;
  chip.innerHTML = glyph;
  chip.append(label);
  chip.addEventListener("click", () => {
    change({ type: "show", item, on: !model.current.show[item] });
    animate(chip.firstElementChild, [{ transform: "scale(0.7)" }, { transform: "none" }], pop());
  });
  byId("chips").append(chip);
  return { chip, item };
});

/* ---------- Behavior ---------- */

const autostart = byId("autostart");
const autostartModel = new AutostartModel(autostartCalls(), (state) => {
  autostart.hidden = state === null;
  byId("autostart-blocked").hidden = state !== "blocked";
  setChecked(autostart, state === "on");
});
autostart.addEventListener("click", () => void autostartModel.toggle());
const takeOver = byId("take-over");
takeOver.addEventListener("click", () => {
  change({ type: "takeOver", on: !model.current.taskbar.takeOver });
});
const hideCompletely = byId("hide-completely") as HTMLButtonElement;
hideCompletely.addEventListener("click", () => {
  change({ type: "hideCompletely", on: !model.current.taskbar.hideCompletely });
});
const shortcutSwitch = byId("shortcut");
shortcutSwitch.addEventListener("click", () => {
  change({ type: "shortcut", on: !model.current.launcher.shortcut });
});
let shortcut = NO_SHORTCUT;
let askShortcut = async (): Promise<void> => {};
const followShortcut = async (): Promise<void> => {
  askShortcut = await watchShortcut((payload) => {
    shortcut = applyShortcutPayload(shortcut, payload);
    byId("shortcut-hint").textContent = shortcutHint(shortcut.state);
  });
};
const dockSwitch = byId("dock");
dockSwitch.addEventListener("click", () => {
  change({ type: "dock", on: !model.current.island.dock });
});
const slideAway = byId("slide-away") as HTMLButtonElement;
slideAway.addEventListener("click", () => {
  change({ type: "slideAway", on: !model.current.island.slideAway });
});
const fullscreen = byId("fullscreen");
fullscreen.addEventListener("click", () => {
  change({ type: "hideInFullscreen", on: !model.current.island.hideInFullscreen });
});

/* ---------- Lyrics ---------- */

const lyricsSwitch = byId("lyrics");
lyricsSwitch.addEventListener("click", () => {
  change({ type: "lyrics", on: !model.current.lyrics.find });
});

/* ---------- Updates ---------- */

const checkUpdates = byId("check-updates");
checkUpdates.addEventListener("click", () => {
  change({ type: "checkUpdates", on: !model.current.updates.check });
});
const updateRow = byId("update");
const updateText = byId("update-text");
const updateButton = byId("update-button") as HTMLButtonElement;
let update: UpdatePayload = NO_UPDATE;

function showUpdate(payload: UpdatePayload): void {
  update = applyUpdatePayload(update, payload);
  const { text, button } = settingsLine(update);
  updateRow.hidden = update.current === "";
  updateText.textContent = text;
  updateButton.textContent = button.label;
  updateButton.disabled = button.busy;
  updateButton.dataset.command = button.command;
}

updateButton.addEventListener("click", () => {
  runUpdate(settingsLine(update).button.command);
});

/* ---------- The window ---------- */

function render(settings: Settings): void {
  const { taskbar, theme, island, show } = settings;
  screenBox.dataset.edge = island.edge;
  edgeRadios.select(island.edge);
  byId("slide-hint").textContent = `Point at the ${island.edge} edge to bring it back`;
  screenBox.dataset.place = island.place;
  placeRadios.select(island.place);
  screenBox.classList.toggle("is-taken-over", taskbar.takeOver);
  screenBox.classList.toggle("is-docked", island.dock);
  setChecked(byId("seasons"), followsSeasons(theme));
  for (const { chip, item } of chips) {
    chip.setAttribute("aria-pressed", String(show[item]));
  }
  setChecked(takeOver, taskbar.takeOver);
  byId("take-over-hint").textContent =
    taskbar.takeOver && taskbar.hideCompletely
      ? "It comes back when you quit Islet"
      : "It still slides in from its screen edge";
  setChecked(hideCompletely, taskbar.hideCompletely);
  // A taskbar Islet leaves alone stays in sight.
  hideCompletely.disabled = !taskbar.takeOver;
  setChecked(shortcutSwitch, settings.launcher.shortcut);
  setChecked(dockSwitch, island.dock);
  setChecked(slideAway, island.slideAway);
  // Nothing reaches under a docked island, so it has nothing to slide away from.
  slideAway.disabled = island.dock;
  setChecked(fullscreen, island.hideInFullscreen);
  setChecked(lyricsSwitch, settings.lyrics.find);
  setChecked(checkUpdates, settings.updates.check);
  // In a normal browser nothing has to be saved first.
  if (!isTauri()) {
    void followTheme(settings);
  }
}

/** Rust has the theme setting only once it is saved, so wear it then. */
function followTheme(settings: Settings): Promise<void> {
  const key = JSON.stringify([settings.theme, day]);
  if (key === shownTheme) {
    return Promise.resolve();
  }
  shownTheme = key;
  return wearTheme(settings);
}

function close(): void {
  if (isTauri()) {
    getCurrentWindow()
      .close()
      .catch((err: unknown) => {
        console.error("failed to close the settings", err);
      });
  }
}

byId("close").addEventListener("click", close);
window.addEventListener("keydown", (event) => {
  if (event.key === "Escape") {
    close();
  }
});
// A theme added in File Explorer, a change in Windows' settings, or a
// shortcut another app let go is there on the way back.
window.addEventListener("focus", () => {
  void loadThemes();
  void autostartModel.refresh();
  askShortcut().catch((err: unknown) => {
    console.error("failed to ask for the launcher shortcut", err);
  });
});

/** Makes the window as tall as the sheet, and shows it the first time. */
function fit(): void {
  if (isTauri()) {
    invoke("fit_settings", { height: parts.offsetHeight + ROOM }).catch((err: unknown) => {
      console.error("failed to show the settings", err);
    });
  }
}

async function start(): Promise<void> {
  if (import.meta.env.DEV && !isTauri()) {
    const { demoThemes, demoTheme } = await import("./themeDemo");
    findThemes = async () => demoThemes();
    findTheme = async ({ theme }) => demoTheme(theme.id ?? (theme.auto ? "winter" : null));
    document.body.classList.add("is-demo");
    showUpdate({
      revision: 0,
      current: "0.2.0",
      portable: false,
      state: { kind: "available", version: "0.3.0" },
    });
  }
  render(model.current);
  let latest = model.current;
  watchDay((today) => {
    day = today;
    void followTheme(latest);
  });
  await watchSettings((payload) => {
    latest = payload.settings;
    model.receive(payload);
    void followTheme(latest);
  });
  await Promise.all([
    loadThemes(),
    autostartModel.refresh(),
    followShortcut(),
    watchUpdate(showUpdate),
    document.fonts.ready,
  ]);
}

trackTears(sheet);
start()
  .catch((err: unknown) => {
    console.error("failed to load the settings", err);
  })
  .finally(() => {
    fit();
    new ResizeObserver(fit).observe(parts);
  });
