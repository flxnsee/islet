import type { IconCache } from "./apps";
import { fillAppArt } from "./appsView";
import type { Dropdown } from "./dropdown";
import { button, element } from "./dom";
import { icon } from "./icons";
import {
  type InstalledApp,
  type LauncherMemory,
  type LauncherMemoryCommand,
  MOST_USED,
  MAX_LAUNCHER_PINS,
  applyPins,
  applyHidden,
  appsByIds,
  launcherKey,
  moveSelection,
  searchApps,
} from "./launcher";
import { SHORTCUT, type ShortcutState, startTip } from "./shortcut";

/** Key the launcher opens the dropdown with. */
export const LAUNCHER = "launcher";

/** What the launcher needs from the rest of the island. */
export interface LauncherOptions {
  dropdown: Dropdown;
  icons: IconCache;
  /** Reads the installed apps, sorted by name. */
  loadApps: () => Promise<InstalledApp[]>;
  /** Reads pins, usage and hidden apps. */
  loadMemory: () => Promise<LauncherMemory>;
  /** Saves an edit and returns the updated launcher state. */
  remember: (command: LauncherMemoryCommand) => Promise<LauncherMemory>;
  /** Starts an app. */
  onLaunch: (app: string) => Promise<void>;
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

/** How far the pointer moves before a press on a pinned app becomes a drag. */
const DRAG_THRESHOLD = 5;

/** A pinned app being dragged to a new place. */
interface Drag {
  app: string;
  tile: HTMLElement;
  pointer: number;
  x: number;
  y: number;
  /** Whether the pointer moved far enough to count as a drag. */
  moved: boolean;
  /** The other tiles when the drag started, by their place among the pins. */
  rects: DOMRect[];
  /** Where the app would go if dropped now. */
  target: number | null;
}

/**
 * The Start button at the head of the line, and the launcher it opens: a
 * search over the installed apps, with a way to Windows' tools and the
 * power buttons.
 *
 * Alt+Space opens it from any window, and closes it again.
 *
 * Before you type, it shows the apps pinned to it, as Start does, and
 * lists the apps started from it most before all the others. A pin on
 * each app pins it, and pinned apps can be dragged into a new order.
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
  private loadFailed = false;
  private launching = false;
  private feedback: HTMLElement | null = null;
  private opening = 0;
  private memoryQueue = Promise.resolve();
  private memoryRequest = 0;
  private memory: LauncherMemory = { pins: [], used: [], hidden: [] };
  private memoryReady = false;
  private mode: "browse" | "hide" | "restore" = "browse";
  private readonly checked = new Set<string>();
  private actions: HTMLElement | null = null;
  private confirm: HTMLButtonElement | null = null;
  private menu: HTMLButtonElement | null = null;
  private results: InstalledApp[] = [];
  /** How many of the results are the most used, listed under their own head. */
  private mostUsed = 0;
  private selected = 0;
  private choseResult = false;
  private input: HTMLInputElement | null = null;
  private pinned: HTMLElement | null = null;
  private list: HTMLElement | null = null;
  private readonly rows = new Map<number, HTMLElement>();
  private readonly tiles = new Map<string, HTMLElement>();
  private observer: ResizeObserver | null = null;
  private drag: Drag | null = null;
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
    // Tab can move focus from search to the list or an action.
    window.addEventListener("keydown", (event) => {
      if (this.isOpen && event.key === "Escape" && !event.isComposing && !event.defaultPrevented) {
        event.preventDefault();
        this.escape();
      }
    });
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
    const opening = ++this.opening;
    this.handedOff = false;
    this.launching = false;
    this.loadFailed = false;
    // Enter starts the first app, not whichever was selected last time.
    this.selected = 0;
    this.choseResult = false;
    dropdown.open(LAUNCHER, this.button, LAUNCHER, (el) => this.fill(el), {
      stayOnLeave: true,
      onClose: () => this.closed(),
    });
    this.options
      .onFocus(true, false)
      .catch((err: unknown) => console.error("launcher_focus failed", err))
      .finally(() => this.input?.focus());
    this.input?.focus();
    this.loadApps(opening);
    this.syncMemory();
  }

  private loadApps(opening: number): void {
    if (this.loadFailed) {
      this.loadFailed = false;
      this.redraw();
    }
    this.options
      .loadApps()
      .then((apps) => {
        if (opening !== this.opening) return;
        this.apps = apps;
        this.loaded = true;
      })
      .catch((err: unknown) => {
        if (opening !== this.opening) return;
        this.loadFailed = true;
        this.loaded = false;
        this.apps = [];
        console.error("launcher_apps failed", err);
      })
      .finally(() => {
        if (opening === this.opening) this.redraw();
      });
  }

  /** Keep writes in click order. A late snapshot must not undo newer optimistic changes. */
  private syncMemory(command?: LauncherMemoryCommand): void {
    const request = ++this.memoryRequest;
    this.memoryQueue = this.memoryQueue.then(async () => {
      try {
        const memory = command === undefined
          ? await this.options.loadMemory()
          : await this.options.remember(command);
        if (request === this.memoryRequest) this.setMemory(memory);
      } catch (err) {
        console.error("launcher memory failed", err);
        if (request !== this.memoryRequest) return;
        if (command !== undefined) this.syncMemory();
        else this.setMemory(this.memory);
      }
    });
  }

  private setMemory(memory: LauncherMemory): void {
    this.memoryReady = true;
    this.memory = memory;
    this.redraw();
  }

  /** Shows the apps again, keeping the selection and the list's scroll. */
  private redraw(): void {
    if (this.isOpen) {
      this.search(false);
    }
  }

  private closed(): void {
    this.endDrag(false);
    this.observer?.disconnect();
    this.observer = null;
    this.dismissMenu();
    this.actions = null;
    this.confirm = null;
    this.mode = "browse";
    this.checked.clear();
    this.input = null;
    this.feedback = null;
    this.pinned = null;
    this.list = null;
    this.results = [];
    this.rows.clear();
    this.tiles.clear();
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

    const pinned = element("div", "pinned", el);
    pinned.setAttribute("role", "group");
    pinned.setAttribute("aria-label", "Pinned apps");
    pinned.hidden = true;
    this.pinned = pinned;

    const list = element("div", "results", el);
    list.id = "launcher-results";
    list.setAttribute("role", "listbox");
    list.setAttribute("aria-label", "Apps");
    this.list = list;
    list.style.setProperty("--row-height", `${ROW_HEIGHT}px`);
    list.addEventListener("scroll", () => this.drawRows());
    this.observer = new ResizeObserver(() => this.drawRows());
    this.observer.observe(list);

    this.feedback = element("div", "launch-error", el);
    this.feedback.setAttribute("role", "alert");
    this.feedback.hidden = true;
    this.actions = element("div", "actions", el);
    this.renderActions();
    this.search(false);
  }

  private renderActions(): void {
    const actions = this.actions;
    if (!actions) return;
    actions.replaceChildren();
    this.confirm = null;
    if (this.mode === "browse") {
      const start = button("", actions);
      start.innerHTML = `${icon("power")}<span>Power and tools</span>`;
      start.addEventListener("click", () => this.options.onMenu());
      const hidden = button("hidden-apps", actions);
      hidden.textContent = "Hidden apps";
      hidden.addEventListener("click", () => this.setMode("restore"));
      return;
    }
    const cancel = button("cancel", actions);
    cancel.textContent = "Cancel";
    cancel.addEventListener("click", () => this.setMode("browse"));
    this.confirm = button("apply-visibility", actions);
    this.confirm.dataset.tint = "lilac";
    this.confirm.addEventListener("click", () => {
      if (!this.checked.size) return;
      const apps = [...this.checked];
      const hidden = this.mode === "hide";
      this.memory.hidden = applyHidden(this.memory.hidden, apps, hidden);
      this.setMode("browse");
      this.syncMemory({ type: "setHidden", apps, hidden });
    });
    this.updateCount();
  }

  private updateCount(): void {
    if (!this.confirm) return;
    const action = this.mode === "hide" ? "Hide" : "Restore";
    this.confirm.textContent = `${action} (${this.checked.size})`;
    this.confirm.disabled = this.checked.size === 0;
  }

  private setMode(mode: LauncherView["mode"], app?: string): void {
    if (!this.input || !this.list) return;
    this.dismissMenu();
    this.mode = mode;
    this.checked.clear();
    if (app) this.checked.add(app);
    this.list.setAttribute("aria-multiselectable", String(mode !== "browse"));
    const label = mode === "restore" ? "Hidden apps" : mode === "hide" ? "Hide apps" : "Search apps";
    this.list.setAttribute("aria-label", label);
    this.input.placeholder = label;
    this.input.setAttribute("aria-label", label);
    this.input.value = "";
    this.input.focus();
    this.renderActions();
    this.search(true);
    if (app) this.select(this.results.findIndex((entry) => entry.id === app), true);
  }

  private escape(): void {
    if (this.menu) {
      this.dismissMenu();
      this.input?.focus();
    } else if (this.mode !== "browse") this.setMode("browse");
    else this.options.dropdown.close();
  }

  private dismissMenu(): void {
    const menu = this.menu;
    this.menu = null;
    menu?.remove();
  }

  private addHideMenu(target: HTMLElement, id: string): void {
    target.addEventListener("contextmenu", (event) => {
      event.preventDefault();
      const panel = this.actions?.parentElement;
      if (!panel) return;
      this.dismissMenu();
      const menu = button("hide-apps", panel);
      this.menu = menu;
      menu.textContent = "Hide apps";
      const rect = panel.getBoundingClientRect();
      menu.style.left = `clamp(6px, ${event.clientX - rect.left}px, 100% - 116px)`;
      menu.style.top = `clamp(6px, ${event.clientY - rect.top}px, 100% - 42px)`;
      menu.addEventListener("blur", () => {
        if (this.menu === menu) this.dismissMenu();
      });
      menu.addEventListener("click", () => this.setMode("hide", id));
      menu.focus({ preventScroll: true });
    });
  }

  private activate(app: InstalledApp): void {
    if (this.mode === "browse") return this.launch(app);
    if (!this.checked.delete(app.id)) this.checked.add(app.id);
    this.updateCount();
    this.redraw();
    this.input?.focus({ preventScroll: true });
  }

  /** Runs the search in the box and redraws the results. */
  private search(fromTyping: boolean): void {
    if (fromTyping) {
      this.choseResult = false;
      if (this.feedback) this.feedback.hidden = true;
    }
    const chosen = this.choseResult ? this.results[this.selected]?.id : undefined;
    const wasMostUsed = this.selected < this.mostUsed;
    const query = this.input?.value ?? "";
    const typed = query.trim() !== "";
    const hidden = new Set(this.memory.hidden);
    const apps = this.memoryReady
      ? this.apps.filter((app) => hidden.has(app.id) === (this.mode === "restore"))
      : [];
    if (typed || this.mode !== "browse") {
      this.results = searchApps(apps, query, undefined, this.memory.used);
      this.mostUsed = 0;
    } else {
      // The most used first, then every app, as Start lists them.
      const most = appsByIds(apps, this.memory.used).slice(0, MOST_USED);
      this.results = [...most, ...apps];
      this.mostUsed = most.length;
    }
    if (chosen !== undefined) {
      // One app can appear twice. Prefer the same section after a refresh.
      let index = this.results.findIndex((app, i) =>
        app.id === chosen && (i < this.mostUsed) === wasMostUsed,
      );
      if (index < 0) index = this.results.findIndex((app) => app.id === chosen);
      this.selected = index;
    } else {
      this.selected = 0;
    }
    // The rows first: until they are redrawn they stand for the old results.
    this.renderResults(query, fromTyping);
    this.renderPinned(typed || this.mode !== "browse");
  }

  /* ---------- Pinned apps ---------- */

  private renderPinned(typed: boolean): void {
    const pinned = this.pinned;
    if (pinned === null || this.drag !== null) {
      return;
    }
    this.tiles.clear();
    pinned.replaceChildren();
    const pins = this.memory.pins.filter((id) => !this.memory.hidden.includes(id));
    const apps = typed ? [] : appsByIds(this.apps, pins);
    const installed = new Set(apps.map((app) => app.id));
    const missing = typed || !this.loaded ? [] : pins.filter((id) => !installed.has(id));
    pinned.hidden = apps.length + missing.length === 0;
    if (!pinned.hidden) {
      const full = this.memory.pins.length >= MAX_LAUNCHER_PINS;
      const label = full ? `Pinned (${MAX_LAUNCHER_PINS} of ${MAX_LAUNCHER_PINS})` : "Pinned";
      element("div", "cap-row", pinned).append(this.caption(label));
      const grid = element("div", "pin-grid", pinned);
      for (const app of apps) {
        this.addTile(grid, app);
      }
      // A catalogue can be temporarily incomplete. Leave removal to the user.
      for (const id of missing) {
        const remove = button("tile unavailable", grid);
        remove.title = `Unpin ${id}`;
        remove.setAttribute("aria-label", remove.title);
        remove.innerHTML = icon("unpin");
        element("span", "t", remove).textContent = id.replace(/^[^:]+:/, "");
        remove.addEventListener("click", () => this.change({ type: "unpin", app: id }));
      }
    }
    this.showIcons();
  }

  private caption(text: string): HTMLElement {
    const span = element("span", "");
    span.textContent = text;
    return span;
  }

  private addTile(grid: HTMLElement, app: InstalledApp): void {
    const tile = element("div", "tile", grid);
    this.tiles.set(app.id, tile);
    this.addHideMenu(tile, app.id);
    tile.setAttribute("role", "button");
    tile.dataset.app = app.id;
    tile.title = app.name;
    const art = element("div", "app-art", tile);
    fillAppArt(art, app, this.options.icons, this.iconLoaded);
    element("span", "t", tile).textContent = app.name;
    const unpin = button("x", tile);
    unpin.tabIndex = -1;
    unpin.innerHTML = icon("unpin");
    unpin.setAttribute("aria-label", `Unpin ${app.name}`);
    unpin.addEventListener("pointerdown", (event) => event.stopPropagation());
    unpin.addEventListener("click", (event) => {
      event.stopPropagation();
      this.change({ type: "unpin", app: app.id });
    });
    tile.addEventListener("pointerdown", (event) => this.startDrag(event, app.id, tile));
    tile.addEventListener("pointermove", (event) => this.moveDrag(event));
    const finish = (event: PointerEvent): void => {
      if (this.drag?.pointer === event.pointerId) this.endDrag(event.type === "pointerup");
    };
    tile.addEventListener("pointerup", finish);
    tile.addEventListener("pointercancel", finish);
    tile.addEventListener("lostpointercapture", finish);
    tile.addEventListener("click", () => {
      // The click that ends a drag starts nothing.
      if (!tile.classList.contains("was-dragged")) {
        this.launch(app);
      }
      tile.classList.remove("was-dragged");
    });
  }

  private startDrag(event: PointerEvent, app: string, tile: HTMLElement): void {
    if (event.button !== 0 || this.drag !== null) {
      return;
    }
    tile.setPointerCapture(event.pointerId);
    const rects = [...this.tiles.values()].map((other) => other.getBoundingClientRect());
    this.drag = {
      app,
      tile,
      pointer: event.pointerId,
      x: event.clientX,
      y: event.clientY,
      moved: false,
      rects,
      target: null,
    };
  }

  private moveDrag(event: PointerEvent): void {
    const drag = this.drag;
    if (drag === null || event.pointerId !== drag.pointer) {
      return;
    }
    if ((event.buttons & 1) === 0) {
      this.endDrag(false);
      return;
    }
    const dx = event.clientX - drag.x;
    const dy = event.clientY - drag.y;
    if (!drag.moved) {
      if (Math.hypot(dx, dy) < DRAG_THRESHOLD) {
        return;
      }
      drag.moved = true;
      drag.tile.classList.add("dragging");
    }
    drag.tile.style.translate = `${dx}px ${dy}px`;
    const target = drag.rects.findIndex(
      (rect) =>
        event.clientX >= rect.left &&
        event.clientX < rect.right &&
        event.clientY >= rect.top &&
        event.clientY < rect.bottom,
    );
    drag.target = target === -1 ? null : target;
    const tiles = [...this.tiles.values()];
    tiles.forEach((tile, i) => {
      tile.classList.toggle("drop-target", tile !== drag.tile && i === drag.target);
    });
  }

  /** Ends a drag, moving the app to where it was dropped if `drop`. */
  private endDrag(drop: boolean): void {
    const drag = this.drag;
    if (drag === null) {
      return;
    }
    this.drag = null;
    if (!drag.moved) {
      return;
    }
    drag.tile.classList.remove("dragging");
    drag.tile.classList.add("was-dragged");
    drag.tile.style.translate = "";
    for (const tile of this.tiles.values()) {
      tile.classList.remove("drop-target");
    }
    const from = this.memory.pins.indexOf(drag.app);
    // The tiles show only installed pins, so find the target among all pins.
    const over = drag.target === null ? undefined : [...this.tiles.keys()][drag.target];
    const to = over === undefined ? -1 : this.memory.pins.indexOf(over);
    if (drop && to !== -1 && to !== from) {
      this.change({ type: "movePin", app: drag.app, index: to });
    } else {
      this.redraw();
    }
  }

  /** Changes the pins, shown at once, then as Rust keeps them. */
  private change(command: LauncherMemoryCommand): void {
    this.setMemory({ ...this.memory, pins: applyPins(this.memory.pins, command) });
    this.input?.focus({ preventScroll: true });
    this.syncMemory(command);
  }

  /* ---------- Results ---------- */

  /** The row a result sits in, after the heads of the most used and all apps. */
  private rowOf(index: number): number {
    if (this.mostUsed === 0) {
      return index;
    }
    return index < this.mostUsed ? index + 1 : index + 2;
  }

  /** The result in `row`, or the nearest one after a head. */
  private indexAt(row: number): number {
    if (this.mostUsed === 0) {
      return row;
    }
    return row <= this.mostUsed ? Math.max(0, row - 1) : row - 2;
  }

  private renderResults(query: string, fromTyping: boolean): void {
    const list = this.list;
    if (list === null) {
      return;
    }
    // Emptying the list would scroll it back to the top.
    const scrolled = fromTyping ? 0 : list.scrollTop;
    this.rows.clear();
    list.replaceChildren();
    if (this.results.length === 0) {
      this.showIcons();
      const empty = element("div", "empty", list);
      if (this.loadFailed) {
        empty.textContent = "Could not load apps. ";
        const retry = button("retry", empty);
        retry.textContent = "Try again";
        retry.addEventListener("click", () => {
          this.input?.focus();
          this.loadApps(this.opening);
        });
      } else {
        empty.textContent = !this.loaded || !this.memoryReady
          ? "Finding your apps…"
          : query.trim() === ""
            ? (this.mode === "restore" ? "No hidden apps" : "No apps found")
            : `No apps match “${query.trim()}”`;
      }
      this.input?.removeAttribute("aria-activedescendant");
      return;
    }
    // One spacer keeps the scrollbar the size of the whole catalogue.
    const spacer = element("div", "results-space", list);
    const heads = this.mostUsed === 0 ? 0 : 2;
    spacer.style.height = `${(this.results.length + heads) * ROW_HEIGHT}px`;
    if (this.mostUsed > 0) {
      this.addHead(list, "Most used", 0);
      this.addHead(list, "All apps", this.mostUsed + 1);
    }
    list.scrollTop = scrolled;
    this.drawRows();
    this.select(this.selected, fromTyping);
  }

  private addHead(list: HTMLElement, text: string, row: number): void {
    const head = element("div", "results-head", list);
    head.setAttribute("role", "presentation");
    head.style.top = `${row * ROW_HEIGHT}px`;
    head.textContent = text;
  }

  /** Keep a few extra rows above and below the viewport for scrolling.
   * The selected option stays in the DOM for aria-activedescendant. */
  private drawRows(): void {
    const list = this.list;
    if (list === null || this.results.length === 0) return;
    const firstRow = Math.max(0, Math.floor(list.scrollTop / ROW_HEIGHT) - 3);
    const endRow = Math.ceil((list.scrollTop + list.clientHeight) / ROW_HEIGHT) + 3;
    const first = this.indexAt(firstRow);
    const end = Math.min(this.results.length, this.indexAt(endRow));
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
    this.showIcons();
  }

  /** Keeps the icons of the apps on screen, and lets the others go. */
  private showIcons(): void {
    const ids = [...this.rows.keys()].flatMap((i) => this.results[i]?.id ?? []);
    this.options.icons.setVisible("launcher", [...ids, ...this.tiles.keys()]);
  }

  private addRow(list: HTMLElement, i: number): void {
    if (this.rows.has(i)) return;
    const app = this.results[i];
    if (app === undefined) return;
    const row = element("div", "li", list);
    this.rows.set(i, row);
    row.id = `launcher-${i}`;
    row.dataset.app = app.id;
    row.style.top = `${this.rowOf(i) * ROW_HEIGHT}px`;
    row.setAttribute("role", "option");
    row.setAttribute("aria-posinset", String(i + 1));
    row.setAttribute("aria-setsize", String(this.results.length));
    row.setAttribute("aria-selected", "false");
    const art = element("div", "app-art", row);
    fillAppArt(art, app, this.options.icons, this.iconLoaded);
    element("span", "t", row).textContent = app.name;
    if (this.mode === "browse") {
      this.addHideMenu(row, app.id);
      const isPinned = this.memory.pins.includes(app.id);
      const pin = button("x", row);
      pin.tabIndex = -1;
      pin.innerHTML = icon(isPinned ? "unpin" : "pin");
      pin.setAttribute("aria-label", isPinned ? `Unpin ${app.name}` : `Pin ${app.name}`);
      pin.disabled = !isPinned && this.memory.pins.length >= MAX_LAUNCHER_PINS;
      pin.dataset.tip = pin.disabled ? "Pin limit reached" : isPinned ? "Unpin" : "Pin";
      pin.addEventListener("click", (event) => {
        event.stopPropagation();
        this.change({ type: isPinned ? "unpin" : "pin", app: app.id });
      });
    } else {
      const checked = this.checked.has(app.id);
      row.setAttribute("aria-selected", String(checked));
      const check = element("span", "app-check", row);
      check.dataset.tint = "lilac";
      check.textContent = checked ? "✓" : "";
    }
    row.addEventListener("pointermove", () => {
      this.choseResult = true;
      if (this.selected !== i) this.select(i, false);
    });
    row.addEventListener("click", () => this.activate(app));
  }

  private readonly iconLoaded = (id: string): void => {
    for (const [i, row] of this.rows) {
      const app = this.results[i];
      if (app?.id !== id) continue;
      const art = row.querySelector<HTMLElement>(".app-art");
      if (art !== null) fillAppArt(art, app, this.options.icons, this.iconLoaded);
    }
    const tile = this.tiles.get(id);
    const app = this.apps.find((entry) => entry.id === id);
    const art = tile?.querySelector<HTMLElement>(".app-art");
    if (app !== undefined && art !== null && art !== undefined) {
      fillAppArt(art, app, this.options.icons, this.iconLoaded);
    }
  };

  private select(index: number, scroll: boolean): void {
    if (this.list === null || index < 0) return;
    const previous = this.rows.get(this.selected);
    previous?.classList.remove("is-selected");
    if (this.mode === "browse") previous?.setAttribute("aria-selected", "false");
    this.selected = index;
    if (!this.rows.has(index)) this.drawRows();
    const row = this.rows.get(index);
    if (row === undefined) return;
    row.classList.add("is-selected");
    if (this.mode === "browse") row.setAttribute("aria-selected", "true");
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
        this.choseResult = true;
        const delta = action === "next" ? 1 : -1;
        this.select(moveSelection(this.selected, delta, this.results.length), true);
        break;
      }
      case "launch": {
        const app = this.results[this.selected];
        if (app !== undefined) {
          this.activate(app);
        }
        break;
      }
      case "close":
        this.escape();
        break;
    }
  }

  private launch(app: InstalledApp): void {
    if (this.launching) return;
    this.launching = true;
    const opening = this.opening;
    this.options.onLaunch(app.id)
      .then(() => {
        this.syncMemory({ type: "launched", app: app.id });
        if (opening !== this.opening || !this.isOpen) return;
        this.handedOff = true;
        this.options.dropdown.close();
      })
      .catch((err: unknown) => {
        console.error("launcher_launch failed", err);
        if (opening !== this.opening || !this.isOpen) return;
        this.launching = false;
        if (this.feedback) {
          this.feedback.textContent = "Could not open " + app.name + ". Try again.";
          this.feedback.hidden = false;
        }
        this.input?.focus({ preventScroll: true });
      });
  }
}
