import { invoke, isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { type Accent, accentColor, watchAccent } from "./accent";
import type { Background, SeeThrough } from "./background";
import { AutostartModel, autostartCalls } from "./autostart";
import { shortDay, timeFormat } from "./clockFormat";
import { button, element } from "./dom";
import { type IconName, batteryIcon, icon, networkIcon } from "./icons";
import { LookView } from "./look";
import { animate, installEasings, reconcile } from "./motion";
import {
  type Corners,
  type FocusPart,
  type Settings,
  type SettingsChange,
  SettingsModel,
  type IslandSize,
  type ShowItem,
  changeSettings,
  followsSeasons,
  watchSettings,
} from "./settings";
import { matches } from "./settingsSearch";
import { NO_SHORTCUT, applyShortcutPayload, shortcutHint, watchShortcut } from "./shortcut";
import { type ThemePayload, ThemeView, loadTheme, watchDay } from "./theme";
import { lookPreviews, themePreview } from "./themePreview";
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

/** Where the page last open is kept, to open the window there again. */
const LAST_PAGE = "settings-page";

/** What the line can show, and what it means to turn it on. */
const SHOWS: { item: ShowItem; label: string; hint: string; words: string; tint: string; glyph: string }[] = [
  { item: "media", label: "Media", hint: "What is playing, with its buttons", words: "music song player cover", tint: "peach", glyph: icon("music") },
  { item: "notifications", label: "Notifications", hint: "A bell, and a short look at each new one", words: "messages alerts banner peek", tint: "sky", glyph: icon("bell") },
  { item: "battery", label: "Battery", hint: "How full it is, and when it charges", words: "power charger percent", tint: "mint", glyph: batteryIcon(70, false, false) },
  { item: "status", label: "Network and sound", hint: "A click on them opens quick settings", words: "wifi internet volume speaker", tint: "lilac", glyph: networkIcon("wifi", 3, false) },
  { item: "levels", label: "Volume and brightness", hint: "A popup while you change them", words: "sound screen level popup", tint: "butter", glyph: icon("sun") },
  { item: "language", label: "Input language", hint: "Which keyboard you type with", words: "keyboard layout", tint: "butter", glyph: icon("globe") },
  { item: "hiddenIcons", label: "Hidden icons", hint: "The icons apps put in the tray", words: "system tray chevron", tint: "rose", glyph: icon("chevronUp") },
  { item: "privacy", label: "Camera and mic", hint: "A dot while an app uses them", words: "microphone webcam privacy recording", tint: "apricot", glyph: icon("camera") },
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
 * Makes `box` one stop for the Tab key, with the arrow keys moving between
 * its radio buttons, as radio buttons do. Up and down go `columns` further
 * when they are in a grid.
 */
function radioGroup(box: HTMLElement, columns = 1): { select: (value: string) => void } {
  const radios = (): HTMLElement[] => [...box.querySelectorAll<HTMLElement>('[role="radio"]')];
  box.addEventListener("keydown", (event) => {
    const step = { ArrowLeft: -1, ArrowUp: -columns, ArrowRight: 1, ArrowDown: columns }[event.key];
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

/** A row of a few choices that makes a change when one is picked. */
function pick<T extends string>(id: string, onPick: (value: T) => void): (value: T) => void {
  const box = byId(id);
  const radios = radioGroup(box);
  for (const option of box.querySelectorAll<HTMLElement>('[role="radio"]')) {
    // The page lists the values the settings know.
    option.addEventListener("click", () => onPick(option.dataset.value as T));
  }
  return radios.select;
}

/** Wires up a switch, and returns what shows whether it is on. */
function toggle(id: string, change: (on: boolean) => SettingsChange): (on: boolean) => void {
  const el = byId(id);
  el.addEventListener("click", () => {
    void model.change(change(el.getAttribute("aria-checked") !== "true"));
  });
  return (on) => setChecked(el, on);
}

installEasings();
document.querySelectorAll<HTMLElement>("[data-icon]").forEach((el) => {
  el.innerHTML = icon(el.dataset.icon as IconName);
});

const sheet = byId("sheet");
const screenBox = byId("screen");
const screenIsland = byId("screen-island");
const themesBox = byId("themes");
const addTheme = byId("add-theme");
const themeView = new ThemeView();
const lookView = new LookView(lookPreviews);
const spotRadios = radioGroup(screenBox, 3);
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

/* ---------- Pages ---------- */

const find = byId("find") as HTMLInputElement;
const pagesBox = byId("pages");
const nothing = byId("nothing");
const mark = byId("mark");
const tabs = [...byId("tabs").querySelectorAll<HTMLElement>(".tab")];
const pages = tabs.map((tab) => byId(tab.getAttribute("aria-controls") ?? ""));
let open = Math.max(
  0,
  pages.findIndex((page) => page.id === localStorage.getItem(LAST_PAGE)),
);

/** Shows the page at `at`, and ends a search. */
function openPage(at: number): void {
  const tab = tabs[at];
  const page = pages[at];
  if (tab === undefined || page === undefined) {
    return;
  }
  const moved = at !== open || find.value !== "";
  open = at;
  find.value = "";
  localStorage.setItem(LAST_PAGE, page.id);
  showPages();
  if (moved) {
    pagesBox.scrollTop = 0;
    animate(page, [{ opacity: 0, transform: "translateY(8px)" }, { opacity: 1, transform: "none" }]);
  }
}

/** Shows the open page, or everything the search finds. */
function showPages(): void {
  const query = find.value.trim();
  const searching = query !== "";
  sheet.classList.toggle("is-searching", searching);
  tabs.forEach((tab, at) => {
    const selected = at === open;
    tab.setAttribute("aria-selected", String(selected && !searching));
    tab.tabIndex = selected ? 0 : -1;
  });
  mark.dataset.tint = tabs[open]?.dataset.tint ?? "";
  mark.style.setProperty("--at", String(open));

  let found = false;
  pages.forEach((page, at) => {
    let any = false;
    for (const row of page.querySelectorAll<HTMLElement>(".opt, .item")) {
      const hit = !searching || matches(`${row.textContent} ${row.dataset.words ?? ""}`, query);
      row.classList.toggle("is-out", !hit);
      // A switch this copy cannot offer is not there to be found.
      any ||= hit && !row.hidden;
    }
    for (const group of page.querySelectorAll<HTMLElement>(".group")) {
      const rows = group.querySelectorAll<HTMLElement>(".opt, .item");
      group.classList.toggle("is-out", [...rows].every((row) => row.hidden || row.matches(".is-out")));
    }
    page.hidden = searching ? !any : at !== open;
    found ||= any;
  });
  byId("title").textContent = !searching
    ? (tabs[open]?.textContent ?? "")
    : found
      ? "Found"
      : "Nothing found";
  nothing.hidden = found;
  nothing.textContent = found ? "" : `No setting matches “${query}”. Try another word for it.`;
}

tabs.forEach((tab, at) => {
  tab.addEventListener("click", () => openPage(at));
  tab.addEventListener("keydown", (event) => {
    const last = tabs.length - 1;
    const next = {
      ArrowUp: at === 0 ? last : at - 1,
      ArrowDown: at === last ? 0 : at + 1,
      Home: 0,
      End: last,
    }[event.key];
    if (next !== undefined) {
      event.preventDefault();
      openPage(next);
      tabs[next]?.focus();
    }
  });
});

find.addEventListener("input", () => {
  pagesBox.scrollTop = 0;
  showPages();
});
find.addEventListener("keydown", (event) => {
  if ((event.key === "Enter" || event.key === "ArrowDown") && find.value.trim() !== "") {
    event.preventDefault();
    const first = [...pagesBox.querySelectorAll<HTMLElement>("button, [tabindex='0']")].find(
      (el) => el.offsetParent !== null && el.tabIndex === 0 && !el.matches(":disabled"),
    );
    first?.focus();
  }
});

/* ---------- Place ---------- */

for (const spot of screenBox.querySelectorAll<HTMLElement>(".spot")) {
  spot.addEventListener("click", () => {
    const [edge, place] = (spot.dataset.value ?? "").split("-");
    if (
      (edge === "top" || edge === "bottom") &&
      (place === "left" || place === "center" || place === "right")
    ) {
      change({ type: "spot", edge, place });
    }
  });
}

/* ---------- Theme ---------- */

const showMode = pick("mode", (mode: Settings["look"]["mode"]) => change({ type: "colorMode", mode }));
/** How often the island follows a drag through the colours: each step is saved. */
const OWN_COLOR_MS = 120;

/**
 * A few colours and a field for any other. Returns what shows the choice:
 * the value picked, and the colour the field starts from, if there is one.
 */
function colorPick<T extends string>(
  id: string,
  current: () => T,
  onPick: (value: T) => void,
): (value: T, color: string | null) => void {
  const box = byId(id);
  const show = pick(id, onPick);
  const own = byId(`${id}-own`) as HTMLInputElement;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const send = (): void => {
    clearTimeout(timer);
    timer = undefined;
    // A colour field always holds a colour written `#rrggbb`.
    const value = own.value as T;
    if (value !== current()) {
      onPick(value);
    }
  };
  own.addEventListener("input", () => {
    timer ??= setTimeout(send, OWN_COLOR_MS);
  });
  own.addEventListener("change", send);
  return (value, color) => {
    show(value);
    const offered = box.querySelector(`[data-value="${value}"]`) !== null;
    own.classList.toggle("is-chosen", !offered);
    own.setAttribute("aria-label", offered ? "Another colour" : `Your own colour, ${value}`);
    // The user may have moved on already while an earlier step was saved.
    if (color !== null && timer === undefined) {
      own.value = color;
    }
  };
}

const pickAccent = colorPick(
  "accent",
  () => model.current.look.accent,
  (accent: Accent) => change({ type: "accent", accent }),
);
const pickBackground = colorPick(
  "background",
  () => model.current.look.background,
  (background: Background) => change({ type: "background", background }),
);
const showSeeThrough = pick("see-through", (amount: SeeThrough) => change({ type: "seeThrough", amount }));

const showSize = pick("size", (size: IslandSize) => change({ type: "size", size }));
const showCorners = pick("corners", (corners: Corners) => change({ type: "corners", corners }));

/** Shows which background is chosen, and that it decides between light and dark. */
function showBackground(background: Background): void {
  const own = background !== "theme";
  pickBackground(background, own ? background : null);
  byId("background-hint").textContent = own ? "Goes over every theme" : "Comes with the theme";
  byId("mode-hint").textContent = own ? "Your background decides" : "";
  for (const option of byId("mode").querySelectorAll("button")) {
    option.disabled = own;
  }
}

/** Shows which accent colour is chosen. */
function showAccent(accent: Accent): void {
  const color = accentColor(accent, lookView.windowsColor);
  pickAccent(accent, color);
  byId("accent-hint").textContent =
    accent === "theme"
      ? "Comes with the theme"
      : accent !== "windows"
        ? "Goes over every theme"
        : color === null
          ? "Windows gives none"
          : "From Windows' settings";
}

const showParticles = toggle("particles-on", (on) => ({ type: "particles", on }));

/** Says which theme the season brought. */
function showSeason(): void {
  const worn = themeView.current?.name;
  byId("seasons-hint").textContent = !followsSeasons(model.current.theme)
    ? "Off, so the theme you pick stays all year"
    : worn === undefined
      ? "Nothing is in season today, so Islet wears its own look"
      : `${worn} is in season now`;
}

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
      lookView.refresh();
      screenIsland.replaceChildren(themePreview(theme?.styles ?? ""));
      themeRadios.select(theme?.id ?? OWN);
      showSeason();
    })
    .catch((err: unknown) => {
      console.error("failed to load the theme", err);
    });
}

/* ---------- In the line ---------- */

/** The round mark of something the line shows. */
function badge(tint: string, glyph: string): HTMLElement {
  const el = element("span", "badge");
  el.dataset.tint = tint;
  el.innerHTML = glyph;
  return el;
}

const shows = SHOWS.map(({ item, label, hint, words, tint, glyph }) => {
  const row = button("opt", byId("show"));
  row.setAttribute("role", "switch");
  row.dataset.words = words;
  const mark = badge(tint, glyph);
  const text = element("span", "t");
  text.textContent = label;
  element("small", "", text).textContent = hint;
  row.append(mark, text, element("span", "sw"));
  row.addEventListener("click", () => {
    change({ type: "show", item, on: !model.current.show[item] });
  });
  return { row, item };
});

/** Draws the line as the switches have it. */
function showSample({ show, clock }: Settings): void {
  reconcile(
    byId("sample-caps"),
    SHOWS.filter(({ item }) => show[item]).map(({ item, tint, glyph }) => ({
      key: item,
      make: () => {
        const cell = element("div", "cell");
        cell.append(badge(tint, glyph));
        return cell;
      },
    })),
  );
  const now = new Date();
  byId("sample-day").textContent = clock.date ? shortDay(now) : "";
  byId("sample-time").textContent = timeFormat(clock.hours).format(now);
}

const showHours = pick("hours", (hours: Settings["clock"]["hours"]) =>
  change({ type: "clockHours", hours }),
);
const showDate = toggle("clock-date", (on) => ({ type: "clockDate", on }));
const showStay = pick("stay", (stay: Settings["popups"]["stay"]) =>
  change({ type: "popupStay", stay }),
);

/* ---------- Taskbar and startup ---------- */

const autostart = byId("autostart");
const autostartModel = new AutostartModel(autostartCalls(), (state) => {
  autostart.hidden = state === null;
  byId("autostart-hint").textContent =
    state === "blocked"
      ? "Turned off in Windows settings, click to open them"
      : "Islet is there as soon as you sign in";
  setChecked(autostart, state === "on");
});
autostart.addEventListener("click", () => void autostartModel.toggle());
const showTakeOver = toggle("take-over", (on) => ({ type: "takeOver", on }));
const showHideCompletely = toggle("hide-completely", (on) => ({ type: "hideCompletely", on }));
const showShortcut = toggle("shortcut", (on) => ({ type: "shortcut", on }));
let shortcut = NO_SHORTCUT;
let askShortcut = async (): Promise<void> => {};
const followShortcut = async (): Promise<void> => {
  askShortcut = await watchShortcut((payload) => {
    shortcut = applyShortcutPayload(shortcut, payload);
    byId("shortcut-hint").textContent = shortcutHint(shortcut.state);
  });
};

/* ---------- Out of the way ---------- */

const showDock = toggle("dock", (on) => ({ type: "dock", on }));
const showSlideAway = toggle("slide-away", (on) => ({ type: "slideAway", on }));
const showFullscreen = toggle("fullscreen", (on) => ({ type: "hideInFullscreen", on }));

/* ---------- Music and focus ---------- */

const showLyrics = toggle("lyrics", (on) => ({ type: "lyrics", on }));

/** Buttons around a number of minutes, which the arrow keys change too. */
function stepper(box: HTMLElement): (focus: Settings["focus"]) => void {
  // The page names the parts the settings know.
  const part = box.dataset.part as FocusPart;
  const step = Number(box.dataset.step);
  const min = Number(box.dataset.min);
  const max = Number(box.dataset.max);
  const less = button("", box);
  const value = element("span", "", box);
  const more = button("", box);
  less.innerHTML = icon("minimize");
  more.innerHTML = icon("plus");
  less.setAttribute("aria-label", "Shorter");
  more.setAttribute("aria-label", "Longer");
  // The number takes the keyboard for all three.
  less.tabIndex = -1;
  more.tabIndex = -1;
  value.tabIndex = 0;
  value.setAttribute("role", "spinbutton");
  value.setAttribute("aria-labelledby", `${part}-label`);
  value.setAttribute("aria-valuemin", String(min));
  value.setAttribute("aria-valuemax", String(max));
  const set = (minutes: number): void => {
    const next = Math.min(Math.max(minutes, min), max);
    if (next !== model.current.focus[part]) {
      change({ type: "focus", part, minutes: next });
    }
  };
  // A length typed into the settings file may be between two steps.
  const nudge = (by: 1 | -1): void => {
    const steps = model.current.focus[part] / step;
    set((by > 0 ? Math.floor(steps) + 1 : Math.ceil(steps) - 1) * step);
  };
  less.addEventListener("click", () => nudge(-1));
  more.addEventListener("click", () => nudge(1));
  value.addEventListener("keydown", (event) => {
    const act = {
      ArrowDown: () => nudge(-1),
      ArrowLeft: () => nudge(-1),
      ArrowUp: () => nudge(1),
      ArrowRight: () => nudge(1),
      Home: () => set(min),
      End: () => set(max),
    }[event.key];
    if (act !== undefined) {
      event.preventDefault();
      act();
    }
  });
  return (focus) => {
    const minutes = focus[part];
    value.textContent = `${minutes} min`;
    value.setAttribute("aria-valuenow", String(minutes));
    value.setAttribute("aria-valuetext", minutes === 1 ? "1 minute" : `${minutes} minutes`);
    less.disabled = minutes <= min;
    more.disabled = minutes >= max;
  };
}

const steppers = [...document.querySelectorAll<HTMLElement>(".stepper")].map(stepper);

/* ---------- Updates ---------- */

const showCheckUpdates = toggle("check-updates", (on) => ({ type: "checkUpdates", on }));
const version = byId("version");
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

  const { state, current } = update;
  version.hidden = current === "";
  version.textContent = state.kind === "available" ? `${state.version} is out` : `Islet ${current}`;
  if (state.kind === "available") {
    version.dataset.tint = "mint";
  } else {
    delete version.dataset.tint;
  }
}

version.addEventListener("click", () => {
  openPage(pages.indexOf(byId("about")));
});
byId("whats-new").addEventListener("click", () => {
  if (isTauri()) {
    invoke("open_release_notes", { version: update.current }).catch((err: unknown) => {
      console.error("failed to open the release notes", err);
    });
  }
});

updateButton.addEventListener("click", () => {
  runUpdate(settingsLine(update).button.command);
});

/* ---------- Start over ---------- */

/** Wires up a row that makes `change`, but asks first, since there is no way back. */
function resetRow(
  id: string,
  next: SettingsChange,
  { title, question, hint, done }: Record<"title" | "question" | "hint" | "done", string>,
): void {
  const reset = byId(id);
  const no = byId(`${id}-no`);
  const yes = byId(`${id}-yes`);
  const ask = (asking: boolean, text = hint): void => {
    reset.hidden = asking;
    no.hidden = !asking;
    yes.hidden = !asking;
    byId(`${id}-title`).textContent = asking ? question : title;
    byId(`${id}-hint`).textContent = text;
  };
  reset.addEventListener("click", () => {
    ask(true);
    no.focus();
  });
  no.addEventListener("click", () => {
    ask(false);
    reset.focus();
  });
  yes.addEventListener("click", () => {
    change(next);
    ask(false, done);
    reset.focus();
  });
  ask(false);
}

resetRow("reset-look", { type: "resetLook" }, {
  title: "Reset the look",
  question: "Put the look back to how it came?",
  hint: "Everything on this page. Themes you added stay",
  done: "Done. The look is back to how it came",
});
resetRow("reset", { type: "reset" }, {
  title: "Reset all settings",
  question: "Put every setting back to how it came?",
  hint: "Your pinned apps, your themes and starting with Windows stay",
  done: "Done. Everything is back to how it came",
});

/* ---------- The window ---------- */

function render(settings: Settings): void {
  const { taskbar, theme, look, island, show, clock, popups, focus } = settings;
  screenBox.dataset.edge = island.edge;
  screenBox.dataset.place = island.place;
  spotRadios.select(`${island.edge}-${island.place}`);
  screenBox.classList.toggle("is-taken-over", taskbar.takeOver);
  screenBox.classList.toggle("is-docked", island.dock);
  showDock(island.dock);
  showSlideAway(island.slideAway);
  // Nothing reaches under a docked island, so it has nothing to slide away from.
  (byId("slide-away") as HTMLButtonElement).disabled = island.dock;
  byId("slide-hint").textContent = island.dock
    ? "A docked island stays where it is"
    : `Point at the ${island.edge} edge to bring it back`;
  showFullscreen(island.hideInFullscreen);

  showMode(look.mode);
  lookView.set(look);
  showAccent(look.accent);
  showBackground(look.background);
  showSeeThrough(look.seeThrough);
  showSize(look.size);
  showCorners(look.corners);
  showParticles(look.particles);
  setChecked(byId("seasons"), followsSeasons(theme));
  showSeason();

  for (const { row, item } of shows) {
    setChecked(row, show[item]);
  }
  showSample(settings);
  showHours(clock.hours);
  showDate(clock.date);
  showStay(popups.stay);

  showShortcut(settings.launcher.shortcut);
  showTakeOver(taskbar.takeOver);
  byId("take-over-hint").textContent =
    taskbar.takeOver && taskbar.hideCompletely
      ? "It comes back when you quit Islet"
      : "It still slides in from its screen edge";
  showHideCompletely(taskbar.hideCompletely);
  // A taskbar Islet leaves alone stays in sight.
  (byId("hide-completely") as HTMLButtonElement).disabled = !taskbar.takeOver;

  showLyrics(settings.lyrics.find);
  for (const showMinutes of steppers) {
    showMinutes(focus);
  }
  showCheckUpdates(settings.updates.check);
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
    // The first one only leaves the search.
    if (find.value === "") {
      close();
    } else {
      openPage(open);
      find.focus();
    }
  } else if (event.ctrlKey && event.key.toLowerCase() === "f") {
    event.preventDefault();
    find.select();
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

/** Shows the window, once there is something in it. */
function show(): void {
  if (isTauri()) {
    invoke("show_settings").catch((err: unknown) => {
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
    watchAccent((payload) => {
      lookView.receive(payload);
      showAccent(model.current.look.accent);
    }),
    document.fonts.ready,
  ]);
}

showPages();
start()
  .catch((err: unknown) => {
    console.error("failed to load the settings", err);
  })
  .finally(show);
