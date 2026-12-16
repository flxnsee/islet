import type { IconCache } from "./apps";
import { fillAppArt } from "./appsView";
import type { Dropdown } from "./dropdown";
import { element } from "./dom";
import { icon } from "./icons";
import { type InstalledApp, launcherKey, moveSelection, searchApps } from "./launcher";
import { SHORTCUT, type ShortcutState, startTip } from "./shortcut";

/** Key the launcher opens the dropdown with. */
export const LAUNCHER = "launcher";

/** What the launcher needs from the rest of the island. */
export interface LauncherOptions {
  dropdown: Dropdown;
  icons: IconCache;
  /** Reads the installed apps, sorted by name. */
  loadApps: () => Promise<InstalledApp[]>;
  /** Starts an app. */
  onLaunch: (app: string) => void;
  /**
   * Takes the keyboard (`focus`), or gives it back; with `restore`, to the
   * window that had it before.
   */
  onFocus: (focus: boolean, restore: boolean) => Promise<void>;
  /** Opens the menu with Windows' tools and the power buttons. */
  onMenu: () => void;
}

/** Height of a result in CSS pixels, including its padding. */
const ROW_HEIGHT = 34;

/**
 * The Start button at the head of the line, and the launcher it opens: a
 * search over the installed apps, with a way to Windows' tools and the
 * power buttons.
 *
 * Alt+Space opens it from any window, and closes it again.
 *
 * The launcher is the one part of the island that takes the keyboard, so
 * you can type right away. Arrow keys move through the results, Enter
 * starts one, and Escape closes the launcher and gives the keyboard back
 * to the window that had it.
 *
 * The installed apps are read again each time it opens, so new apps show
 * up, while the list from last time is searched in the meantime.
 */
export class LauncherView {
  private readonly button: HTMLElement;
  private readonly options: LauncherOptions;
  private apps: InstalledApp[] = [];
  private loaded = false;
  private results: InstalledApp[] = [];
  private selected = 0;
  private input: HTMLInputElement | null = null;
  private list: HTMLElement | null = null;
  private readonly rows = new Map<number, HTMLButtonElement>();
  private observer: ResizeObserver | null = null;
  /** Set when an app takes the keyboard, so it is not given back. */
  private handedOff = false;

  /** @param button the Start button. */
  constructor(button: HTMLElement, options: LauncherOptions) {
    this.button = button;
    this.options = options;
    button.dataset.tip = startTip("off");
    button.setAttribute("aria-label", "Search apps");
    button.setAttribute("aria-haspopup", "dialog");
    button.innerHTML = icon("start");
    button.addEventListener("click", () => this.toggle());
    // Another window took the keyboard, from a click outside the island.
    window.addEventListener("blur", () => {
      if (this.isOpen) {
        this.options.dropdown.close();
      }
    });
  }

  /** Whether the launcher is open. */
  get isOpen(): boolean {
    return this.options.dropdown.key === LAUNCHER;
  }

  /** Names the shortcut in the tooltip while it works. */
  setShortcut(state: ShortcutState): void {
    this.button.dataset.tip = startTip(state);
    if (state === "on") {
      this.button.setAttribute("aria-keyshortcuts", SHORTCUT);
    } else {
      this.button.removeAttribute("aria-keyshortcuts");
    }
  }

  /** Opens the launcher, or closes it if it is open. */
  toggle(): void {
    const dropdown = this.options.dropdown;
    if (this.isOpen) {
      dropdown.close();
      return;
    }
    this.handedOff = false;
    // Enter starts the first app, not whichever was selected last time.
    this.selected = 0;
    dropdown.open(LAUNCHER, this.button, LAUNCHER, (el) => this.fill(el), {
      stayOnLeave: true,
      onClose: () => this.closed(),
    });
    this.options
      .onFocus(true, false)
      .catch((err: unknown) => console.error("launcher_focus failed", err))
      .finally(() => this.input?.focus());
    this.input?.focus();
    this.options
      .loadApps()
      .then((apps) => {
        this.apps = apps;
        this.loaded = true;
        if (this.isOpen) {
          this.search(false);
        }
      })
      .catch((err: unknown) => {
        console.error("launcher_apps failed", err);
        this.loaded = true;
        if (this.isOpen) {
          this.search(false);
        }
      });
  }

  private closed(): void {
    this.observer?.disconnect();
    this.observer = null;
    this.input = null;
    this.list = null;
    this.results = [];
    this.rows.clear();
    this.options.icons.setVisible("launcher", []);
    // Give the keyboard back unless an app took it, or another window
    // already has it.
    const restore = !this.handedOff && document.hasFocus();
    this.options
      .onFocus(false, restore)
      .catch((err: unknown) => console.error("launcher_focus failed", err));
  }

  private fill(el: HTMLElement): void {
    const search = element("label", "search", el);
    search.innerHTML = icon("search");
    const input = element("input", "", search);
    input.type = "text";
    input.placeholder = "Search apps";
    input.spellcheck = false;
    input.autocomplete = "off";
    input.setAttribute("aria-label", "Search apps");
    input.setAttribute("aria-controls", "launcher-results");
    input.addEventListener("input", () => this.search(true));
    input.addEventListener("keydown", (event) => this.key(event));
    this.input = input;

    const list = element("div", "results", el);
    list.id = "launcher-results";
    list.setAttribute("role", "listbox");
    list.setAttribute("aria-label", "Apps");
    this.list = list;
    list.style.setProperty("--row-height", `${ROW_HEIGHT}px`);
    list.addEventListener("scroll", () => this.drawRows());
    this.observer = new ResizeObserver(() => this.drawRows());
    this.observer.observe(list);

    const actions = element("div", "actions", el);
    const start = element("button", "", actions);
    start.type = "button";
    start.innerHTML = `${icon("power")}<span>Power and tools</span>`;
    start.addEventListener("click", () => this.options.onMenu());

    this.search(false);
  }

  /** Runs the search in the box and redraws the results. */
  private search(fromTyping: boolean): void {
    const query = this.input?.value ?? "";
    this.results = searchApps(this.apps, query);
    if (fromTyping || this.selected >= this.results.length) {
      this.selected = 0;
    }
    this.renderResults(query);
    if (fromTyping && this.list !== null) {
      this.list.scrollTop = 0;
    }
  }

  private renderResults(query: string): void {
    const list = this.list;
    if (list === null) {
      return;
    }
    this.rows.clear();
    list.replaceChildren();
    if (this.results.length === 0) {
      this.options.icons.setVisible("launcher", []);
      const empty = element("div", "empty", list);
      empty.textContent = !this.loaded
        ? "Finding your apps…"
        : query.trim() === ""
          ? "No apps found"
          : `No apps match “${query.trim()}”`;
      this.input?.removeAttribute("aria-activedescendant");
      return;
    }
    // One spacer keeps the scrollbar the size of the whole catalogue.
    const spacer = element("div", "results-space", list);
    spacer.style.height = `${this.results.length * ROW_HEIGHT}px`;
    this.drawRows();
    this.select(this.selected, true);
  }

  /** Keep a few extra rows above and below the viewport for scrolling.
   * The selected option stays in the DOM for aria-activedescendant. */
  private drawRows(): void {
    const list = this.list;
    if (list === null || this.results.length === 0) return;
    const first = Math.max(0, Math.floor(list.scrollTop / ROW_HEIGHT) - 3);
    const end = Math.min(this.results.length, Math.ceil((list.scrollTop + list.clientHeight) / ROW_HEIGHT) + 3);
    for (const [i, row] of this.rows) {
      if (i !== this.selected && (i < first || i >= end)) {
        row.remove();
        this.rows.delete(i);
      }
    }
    for (let i = first; i < end; i++) {
      this.addRow(list, i);
    }
    this.addRow(list, this.selected);
    this.options.icons.setVisible("launcher", [...this.rows.keys()].map((i) => this.results[i].id));
  }

  private addRow(list: HTMLElement, i: number): void {
    if (this.rows.has(i)) return;
    const app = this.results[i];
    const row = element("button", "li", list);
    this.rows.set(i, row);
    row.type = "button";
    row.id = `launcher-${i}`;
    row.tabIndex = -1;
    row.dataset.app = app.id;
    row.style.top = `${i * ROW_HEIGHT}px`;
    row.setAttribute("role", "option");
    row.setAttribute("aria-posinset", String(i + 1));
    row.setAttribute("aria-setsize", String(this.results.length));
    row.setAttribute("aria-selected", "false");
    const art = element("div", "app-art", row);
    fillAppArt(art, app, this.options.icons, this.iconLoaded);
    element("span", "t", row).textContent = app.name;
    row.addEventListener("pointermove", () => {
      if (this.selected !== i) this.select(i, false);
    });
    row.addEventListener("click", () => this.launch(app));
  }

  private readonly iconLoaded = (id: string): void => {
    for (const [i, row] of this.rows) {
      const app = this.results[i];
      if (app.id !== id) continue;
      const art = row.querySelector<HTMLElement>(".app-art");
      if (art !== null) fillAppArt(art, app, this.options.icons, this.iconLoaded);
      return;
    }
  };

  private select(index: number, scroll: boolean): void {
    if (this.list === null || index < 0) return;
    const previous = this.rows.get(this.selected);
    previous?.classList.remove("is-selected");
    previous?.setAttribute("aria-selected", "false");
    this.selected = index;
    if (!this.rows.has(index)) this.drawRows();
    const row = this.rows.get(index);
    if (row === undefined) return;
    row.classList.add("is-selected");
    row.setAttribute("aria-selected", "true");
    this.input?.setAttribute("aria-activedescendant", row.id);
    if (scroll) row.scrollIntoView({ block: "nearest" });
  }

  private key(event: KeyboardEvent): void {
    const action = launcherKey(event);
    if (action === null) {
      return;
    }
    event.preventDefault();
    switch (action) {
      case "next":
      case "previous": {
        const delta = action === "next" ? 1 : -1;
        this.select(moveSelection(this.selected, delta, this.results.length), true);
        break;
      }
      case "launch": {
        const app = this.results[this.selected];
        if (app !== undefined) {
          this.launch(app);
        }
        break;
      }
      case "close":
        this.options.dropdown.close();
        break;
    }
  }

  private launch(app: InstalledApp): void {
    this.handedOff = true;
    this.options.onLaunch(app.id);
    this.options.dropdown.close();
  }
}
