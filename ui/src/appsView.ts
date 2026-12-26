import {
  type AppsCommand,
  type IconCache,
  type PinnedApp,
  type RunningApp,
  type TaskbarItem,
  attentionWindow,
  dropCommand,
  endQuestion,
  findApp,
  findItem,
  itemTooltip,
  placeholderHue,
  placeholderLetter,
  taskbarItems,
  windowTitle,
} from "./apps";
import { button as addButton, listRow } from "./dom";
import type { Dropdown } from "./dropdown";
import { layoutRect } from "./hitArea";
import { icon } from "./icons";
import { type Keyed, animate, kick, onMotionFrame, reconcile, reducedMotion } from "./motion";
import {
  FADE_DELAY,
  FADE_DURATION,
  PREVIEW_DELAY,
  type PreviewRequest,
  fadeOpacity,
  hasPreviews,
} from "./previews";
import { type RecentFile, logFailure } from "./system";

/** How far the pointer moves before a press on an icon becomes a drag. */
const DRAG_THRESHOLD = 5;

/** How long after a drop the row is redrawn from what Rust last sent. */
const DROP_SETTLE = 400;

/** Delay between icons springing in when the row first fills. */
const FIRST_STAGGER = 26;

/** How long an app's menu waits for its recent files before opening without. */
const RECENT_WAIT = 200;

/** How long End task waits for the second click, in milliseconds. */
const SURE_DURATION = 3000;

/** A second click sooner than this is a double click, not an answer. */
const SURE_PAUSE = 400;

/** Key of the divider between pinned apps and other running apps. */
const DIVIDER = "~divider";

/** Dropdown keys: the menu of an app's windows, and their previews. */
const MENU = "app:";
const PREVIEWS = "previews:";

function element<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  className: string,
  parent?: HTMLElement,
): HTMLElementTagNameMap[K] {
  const el = document.createElement(tag);
  el.className = className;
  parent?.append(el);
  return el;
}

/** An icon being dragged along the row. */
interface Drag {
  id: string;
  pointer: number;
  startX: number;
  /** The icon's position among the icons when the drag started. */
  from: number;
  /** Where it would land if dropped now. */
  to: number;
  /** Whether the pointer moved far enough to count as a drag. */
  moving: boolean;
  /** The icons when the drag started, and the centre of each. */
  buttons: HTMLElement[];
  centres: number[];
  /** Distance between neighbouring icons. */
  step: number;
}

/** What the view needs from the rest of the island. */
export interface AppsViewOptions {
  /** Sends a command to Rust. */
  onCommand: (command: AppsCommand) => void;
  icons: IconCache;
  dropdown: Dropdown;
  /** Called when window previews open, move or close. */
  onPreviewsChange: () => void;
  /** Reads the files opened lately in an app. */
  loadRecent: (app: string) => Promise<RecentFile[]>;
  /** Opens one of them. */
  onRecent: (path: string) => void;
  /** Ends an app at once, once the user confirmed it. */
  onEnd: (app: RunningApp) => void;
}

/**
 * The pinned and running apps, in the line itself.
 *
 * Pinned apps come first, then a notch, then running apps that are not
 * pinned. A click works like a click on a taskbar button: it starts a
 * pinned app that is not running, switches to an app, or minimizes it if
 * it is already in front. A group of windows opens a menu of them instead.
 * A middle or Shift click opens a new window, a right click opens the
 * menu with recent files, pin, new window and end task actions, and icons
 * can be dragged to reorder the pins; a running app dragged among them is
 * pinned. Resting on a running app shows live previews of its windows, and once they are
 * open, they follow the pointer from app to app.
 *
 * Icons spring in and out as apps start and quit, and one soft highlight
 * glides to whichever app is in front.
 */
export class AppsView {
  private readonly row: HTMLElement;
  private readonly glide: HTMLElement;
  private readonly options: AppsViewOptions;
  private apps: RunningApp[] = [];
  private items: TaskbarItem[] = [];
  private glideFor: string | null = null;
  private filled = false;
  private alertApp: string | null = null;
  private drag: Drag | null = null;
  /** Set by a drop, so the click that follows it does nothing. */
  private dropped = false;
  private hoverTimer: ReturnType<typeof setTimeout> | undefined;
  /** The recent files of the app whose menu is open. */
  private recent: RecentFile[] = [];
  /** The app whose End task was clicked once, and when. */
  private ending: { id: string; at: number } | null = null;
  private endTimer: ReturnType<typeof setTimeout> | undefined;
  /** When the previews last opened, for fading their thumbnails in. */
  private previewsAt = 0;

  /**
   * @param row the row element, holding a `.glide` highlight.
   */
  constructor(row: HTMLElement, options: AppsViewOptions) {
    this.row = row;
    this.options = options;
    this.glide = row.querySelector<HTMLElement>(".glide") ?? element("span", "glide", row);
    onMotionFrame(() => this.placeGlide());
  }

  /** Shows the pinned and running apps, and keeps an open menu current. */
  render(apps: RunningApp[], pins: PinnedApp[]): void {
    this.apps = apps;
    this.items = taskbarItems(pins, apps);
    this.options.icons.setVisible("taskbar", this.items.map((item) => item.id));
    // Rebuilding the row mid-drag would drop the icon under the pointer.
    if (this.drag === null) {
      this.renderRow();
    }
    this.refreshMenu();
  }

  /** The app that just asked for attention, for the popup; `false` if it is gone. */
  setAlert(appId: string): boolean {
    if (findApp(this.apps, appId) === undefined) {
      return false;
    }
    this.alertApp = appId;
    return true;
  }

  /** The popup content for the app that asked for attention. */
  alertContent(): HTMLElement | null {
    const app = this.alertApp === null ? undefined : findApp(this.apps, this.alertApp);
    if (app === undefined) {
      return null;
    }
    const face = element("div", "pop-face attention");
    this.fillArt(element("div", "app-art", face), app);
    element("b", "", face).textContent = app.name;
    element("span", "", face).textContent = "needs you";
    return face;
  }

  /** The popup content for an app that Windows did not let the island end. */
  endFailedContent(app: RunningApp): HTMLElement {
    const face = element("div", "pop-face attention");
    this.fillArt(element("div", "app-art", face), app);
    element("b", "", face).textContent = app.name;
    element("span", "", face).textContent = "could not be ended";
    return face;
  }

  /** Switches to the window that asked for attention. */
  openAlert(): void {
    const app = this.alertApp === null ? undefined : findApp(this.apps, this.alertApp);
    const window = app === undefined ? undefined : attentionWindow(app);
    if (window !== undefined) {
      this.options.onCommand({ type: "activate", window: window.id });
    }
  }

  private renderRow(): void {
    const keyed: Keyed[] = [];
    for (const item of this.items) {
      if (!item.pinned && keyed.length > 0 && !keyed.some((k) => k.key === DIVIDER)) {
        keyed.push({ key: DIVIDER, make: divider });
      }
      keyed.push({
        key: item.id,
        make: () => this.appButton(item.id),
        update: (el) => this.updateButton(el, item),
      });
    }
    reconcile(this.row, keyed, this.filled ? 0 : FIRST_STAGGER);
    this.filled ||= this.items.length > 0;
    this.row.classList.toggle("is-empty", this.items.length === 0);
    this.placeGlide();
  }

  private appButton(id: string): HTMLButtonElement {
    const button = element("button", "app");
    button.type = "button";
    button.dataset.app = id;
    element("div", "app-art", button);
    element("i", "run", button);

    button.addEventListener("click", (event) => {
      if (this.dropped) {
        this.dropped = false;
        return;
      }
      const item = findItem(this.items, id);
      if (item === undefined) {
        return;
      }
      // Shift and click opens a new window, as on the taskbar.
      if (event.shiftKey) {
        this.launch(id);
        return;
      }
      if ((item.app?.windows.length ?? 0) > 1) {
        this.toggleMenu(id, button);
        return;
      }
      this.options.dropdown.close();
      this.options.onCommand({ type: "click", app: id });
    });
    button.addEventListener("auxclick", (event) => {
      if (event.button === 1) {
        this.launch(id);
      }
    });
    // A middle press would otherwise start the browser's autoscroll.
    button.addEventListener("mousedown", (event) => {
      if (event.button === 1) {
        event.preventDefault();
      }
    });
    button.addEventListener("contextmenu", (event) => {
      event.preventDefault();
      this.toggleMenu(id, button);
    });
    button.addEventListener("pointerenter", () => this.hover(id, button));
    button.addEventListener("pointerleave", () => clearTimeout(this.hoverTimer));
    button.addEventListener("pointerdown", (event) => {
      clearTimeout(this.hoverTimer);
      this.startDrag(event, id, button);
    });
    button.addEventListener("pointermove", (event) => this.moveDrag(event, button));
    button.addEventListener("pointerup", (event) => this.endDrag(event, button, true));
    button.addEventListener("pointercancel", (event) => this.endDrag(event, button, false));
    return button;
  }

  private updateButton(button: HTMLElement, item: TaskbarItem): void {
    const tooltip = itemTooltip(item);
    if (button.dataset.tip !== tooltip) {
      button.dataset.tip = tooltip;
      button.setAttribute("aria-label", tooltip);
    }
    const app = item.app;
    button.classList.toggle("is-pinned", item.pinned);
    button.classList.toggle("is-running", app !== null);
    button.classList.toggle("is-active", app?.active ?? false);
    button.classList.toggle("is-attention", app?.attention ?? false);
    button.classList.toggle("is-group", (app?.windows.length ?? 0) > 1);
    const art = button.querySelector<HTMLElement>(".app-art");
    if (art !== null) {
      this.fillArt(art, item);
    }
  }

  /** Puts the app's icon, or a letter until it loads, into `art`. */
  private fillArt(art: HTMLElement, app: { id: string; name: string }): void {
    fillAppArt(art, app, this.options.icons, this.iconLoaded);
  }

  private readonly iconLoaded = (id: string): void => {
    const item = findItem(this.items, id);
    const art = this.row.querySelector<HTMLElement>(
      `:scope > .app[data-app="${CSS.escape(id)}"] .app-art`,
    );
    if (item !== undefined && art !== null) {
      this.fillArt(art, item);
    }
    this.refreshMenu(true);
  };

  /** Moves the highlight to the app in front, gliding from the last one. */
  private placeGlide(): void {
    const active = this.row.querySelector<HTMLElement>(":scope > .app.is-active:not(.leaving)");
    const glide = this.glide;
    if (active === null) {
      this.glideFor = null;
      glide.classList.remove("on");
      return;
    }
    const x = active.offsetLeft;
    const key = active.dataset.key ?? null;
    if (this.glideFor !== key) {
      if (this.glideFor !== null && glide.classList.contains("on")) {
        const dx = Number.parseFloat(glide.style.left) - x;
        // It stretches a little on the way, like something soft being pulled.
        animate(glide, [
          { transform: `translateX(${dx}px)` },
          { transform: `translateX(${dx * 0.4}px) scaleX(1.22)`, offset: 0.35 },
          { transform: "none" },
        ]);
      }
      this.glideFor = key;
      glide.classList.add("on");
    }
    glide.style.left = `${x}px`;
  }

  /* ---------- Menu of an app's windows ---------- */

  private toggleMenu(id: string, anchor: HTMLElement): void {
    const key = `${MENU}${id}`;
    if (this.options.dropdown.key === key) {
      this.options.dropdown.close();
      return;
    }
    // The recent files go above the actions, so they are there before the
    // menu opens instead of pushing the actions away from the pointer.
    const current = this.options.dropdown.deferOpen();
    const open = (recent: RecentFile[]): void => {
      clearTimeout(timer);
      if (!current() || !anchor.isConnected) return;
      const item = findItem(this.items, id);
      if (item !== undefined) {
        this.recent = recent;
        this.ending = null;
        this.options.dropdown.open(key, anchor, this.menuSignature(item), (el) =>
          this.fillMenu(el, id),
        );
      }
    };
    const timer = setTimeout(() => open([]), RECENT_WAIT);
    this.options.loadRecent(id).then(open, (err: unknown) => {
      logFailure("recent_files")(err);
      open([]);
    });
  }

  /** Describes what the menu of `item` shows, to skip rebuilding it needlessly. */
  private menuSignature(item: TaskbarItem): string {
    const app = item.app;
    return JSON.stringify([
      item.name,
      item.pinned,
      app?.windows ?? null,
      app?.canEnd ?? false,
      app?.alsoEnds ?? null,
      this.recent,
    ]);
  }

  /** Keeps an open menu or previews in step with the app's windows. */
  private refreshMenu(force = false): void {
    const dropdown = this.options.dropdown;
    const key = dropdown.key;
    const previews = key?.startsWith(PREVIEWS) ?? false;
    if (key === null || !(previews || key.startsWith(MENU))) {
      return;
    }
    const id = key.slice(previews ? PREVIEWS.length : MENU.length);
    const item = findItem(this.items, id);
    if (item === undefined || (previews && !hasPreviews(item))) {
      dropdown.close();
      return;
    }
    const salt = force ? `#${performance.now()}` : "";
    if (previews) {
      dropdown.refresh(previewSignature(item) + salt, (el) => this.fillPreviews(el, id));
    } else {
      dropdown.refresh(this.menuSignature(item) + salt, (el) => this.fillMenu(el, id));
    }
  }

  private fillMenu(el: HTMLElement, id: string): void {
    const item = findItem(this.items, id);
    if (item === undefined) {
      return;
    }
    const app = item.app;
    for (const window of app?.windows ?? []) {
      const li = element("button", "li", el);
      li.type = "button";
      li.classList.toggle("is-minimized", window.minimized);
      li.classList.toggle("is-active", window.active);
      li.setAttribute("role", "menuitem");
      this.fillArt(element("div", "app-art", li), item);
      const title = element("span", "t", li);
      title.textContent = app === null ? item.name : windowTitle(app, window);
      title.title = window.title;
      li.addEventListener("click", () => {
        this.options.onCommand({ type: "activate", window: window.id });
        this.options.dropdown.close();
      });

      const toggle = element("span", "x", li);
      toggle.setAttribute("role", "button");
      toggle.setAttribute("aria-label", window.minimized ? "Restore" : "Minimize");
      toggle.innerHTML = icon(window.minimized ? "restore" : "minimize");
      toggle.addEventListener("click", (event) => {
        event.stopPropagation();
        this.options.onCommand({ type: window.minimized ? "activate" : "minimize", window: window.id });
      });

      const close = element("span", "x", li);
      close.setAttribute("role", "button");
      close.setAttribute("aria-label", "Close window");
      close.innerHTML = icon("close");
      close.addEventListener("click", (event) => {
        event.stopPropagation();
        this.options.onCommand({ type: "close", window: window.id });
        // Fold the row away now; Rust confirms a moment later.
        animate(
          li,
          [
            { height: "34px", opacity: 1 },
            { height: "0px", opacity: 0, transform: "translateX(10px)" },
          ],
          { duration: 260, easing: "cubic-bezier(0.4, 0, 0.2, 1)", fill: "forwards" },
        );
      });
    }

    if (this.recent.length > 0) {
      const caption = element("div", "cap-row", el);
      element("span", "", caption).textContent = "Recent";
      for (const file of this.recent) {
        const row = listRow(el, icon("file"), file.name, () => {
          this.options.dropdown.close();
          this.options.onRecent(file.path);
        });
        row.title = file.path;
      }
    }

    const actions = element("div", "actions", el);
    const action = (label: string, svg: string, onClick: () => void): void => {
      const button = element("button", "", actions);
      button.type = "button";
      button.setAttribute("role", "menuitem");
      button.innerHTML = `${svg}<span>${label}</span>`;
      button.addEventListener("click", onClick);
    };
    action(app === null ? "Open" : "New window", icon("plus"), () => this.launch(id));
    action(item.pinned ? "Unpin" : "Pin", icon(item.pinned ? "unpin" : "pin"), () =>
      this.options.onCommand({ type: item.pinned ? "unpin" : "pin", app: id }),
    );
    if (app?.canEnd === true) {
      this.addEndTask(el, app);
    }
  }

  /**
   * End task, on a line of its own below the other actions. The app cannot
   * save anything, so it takes a second click, which the menu still waits
   * for when it is rebuilt in between, such as for a new window title.
   */
  private addEndTask(el: HTMLElement, app: RunningApp): void {
    const button = addButton("end-task", el);
    button.setAttribute("role", "menuitem");
    button.dataset.tint = "rose";
    button.innerHTML = icon("stop");
    const text = element("span", "", button);
    const show = (): void => {
      const sure = this.ending?.id === app.id;
      button.classList.toggle("is-sure", sure);
      text.textContent = sure ? endQuestion(app) : "End task";
    };
    show();
    button.addEventListener("click", () => {
      const now = performance.now();
      if (this.ending?.id !== app.id) {
        this.ending = { id: app.id, at: now };
        clearTimeout(this.endTimer);
        this.endTimer = setTimeout(() => {
          this.ending = null;
          this.refreshMenu(true);
        }, SURE_DURATION);
        show();
        this.options.dropdown.follow();
        return;
      }
      if (now - this.ending.at < SURE_PAUSE) {
        return;
      }
      clearTimeout(this.endTimer);
      this.ending = null;
      this.options.dropdown.close();
      this.options.onEnd(app);
    });
  }

  /* ---------- Window previews ---------- */

  /**
   * The pointer came to rest on an app. With nothing open, its previews
   * open after a moment; while another app's previews are open, they
   * follow the pointer at once, as on the taskbar.
   */
  private hover(id: string, button: HTMLElement): void {
    clearTimeout(this.hoverTimer);
    const key = this.options.dropdown.key;
    if (this.drag !== null || (key !== null && !key.startsWith(PREVIEWS))) {
      return;
    }
    if (key !== null) {
      if (key !== `${PREVIEWS}${id}`) {
        this.openPreviews(id, button);
      }
      return;
    }
    this.hoverTimer = setTimeout(() => {
      if (this.drag === null && this.options.dropdown.key === null && button.matches(":hover")) {
        this.openPreviews(id, button);
      }
    }, PREVIEW_DELAY);
  }

  private openPreviews(id: string, anchor: HTMLElement): void {
    const item = findItem(this.items, id);
    if (item === undefined || !hasPreviews(item) || anchor.closest(".leaving") !== null) {
      return;
    }
    this.previewsAt = performance.now();
    this.options.dropdown.open(
      `${PREVIEWS}${id}`,
      anchor,
      previewSignature(item),
      (el) => this.fillPreviews(el, id),
      { hover: true, onClose: () => this.options.onPreviewsChange() },
    );
    // Run frames until the thumbnails have faded in.
    kick(FADE_DELAY + FADE_DURATION + 100);
    this.options.onPreviewsChange();
  }

  /** A card per window: its icon, title and close button over a live picture. */
  private fillPreviews(el: HTMLElement, id: string): void {
    const item = findItem(this.items, id);
    const app = item?.app;
    if (item === undefined || app === null || app === undefined) {
      return;
    }
    const cards = element("div", "cards", el);
    for (const window of app.windows) {
      const card = element("div", "card", cards);
      card.setAttribute("role", "menuitem");
      card.tabIndex = -1;
      card.classList.toggle("is-active", window.active);
      card.classList.toggle("is-minimized", window.minimized);
      card.classList.toggle("is-attention", window.attention);
      const head = element("div", "card-head", card);
      this.fillArt(element("div", "app-art", head), item);
      const title = element("span", "t", head);
      title.textContent = windowTitle(app, window);
      title.title = window.title;

      const close = element("button", "x", head);
      close.type = "button";
      close.setAttribute("aria-label", "Close window");
      close.innerHTML = icon("close");
      close.addEventListener("click", (event) => {
        event.stopPropagation();
        this.closeFromPreview(card, window.id);
      });

      // The window manager draws the live picture over this frame; the
      // icon only shows for a window it cannot draw.
      const thumb = element("div", "thumb", card);
      thumb.dataset.window = String(window.id);
      this.fillArt(element("div", "app-art", thumb), item);

      card.addEventListener("click", () => {
        this.options.onCommand({ type: "activate", window: window.id });
        this.options.dropdown.close();
      });
      // A middle click closes the window, as on the taskbar.
      card.addEventListener("mousedown", (event) => {
        if (event.button === 1) {
          event.preventDefault();
        }
      });
      card.addEventListener("auxclick", (event) => {
        if (event.button === 1) {
          this.closeFromPreview(card, window.id);
        }
      });
    }
  }

  private closeFromPreview(card: HTMLElement, window: number): void {
    this.options.onCommand({ type: "close", window });
    // Dim the card now; Rust confirms a moment later. An app may also ask
    // to save first, and then the window stays.
    card.classList.add("is-closing");
  }

  /** Where each open preview's live thumbnail goes, for Rust. */
  previewRequests(): PreviewRequest[] {
    const dropdown = this.options.dropdown;
    const el = dropdown.element;
    if (el === null || !(dropdown.key?.startsWith(PREVIEWS) ?? false)) {
      return [];
    }
    const opacity = fadeOpacity(performance.now() - this.previewsAt, reducedMotion());
    return [...el.querySelectorAll<HTMLElement>(".thumb[data-window]")].map((thumb) => ({
      window: Number(thumb.dataset.window),
      ...layoutRect(thumb),
      opacity,
    }));
  }

  private launch(id: string): void {
    this.options.onCommand({ type: "launch", app: id });
    this.options.dropdown.close();
  }

  /* ---------- Dragging to reorder ---------- */

  private icons(): HTMLElement[] {
    return [...this.row.querySelectorAll<HTMLElement>(":scope > .app:not(.leaving)")];
  }

  private startDrag(event: PointerEvent, id: string, button: HTMLElement): void {
    if (event.button !== 0 || this.drag !== null) {
      return;
    }
    const buttons = this.icons();
    const from = buttons.indexOf(button);
    if (from === -1) {
      return;
    }
    const centres = buttons.map((b) => b.offsetLeft + b.offsetWidth / 2);
    const step =
      centres.length > 1
        ? ((centres.at(-1) ?? 0) - (centres[0] ?? 0)) / (centres.length - 1)
        : button.offsetWidth;
    this.drag = {
      id,
      pointer: event.pointerId,
      startX: event.clientX,
      from,
      to: from,
      moving: false,
      buttons,
      centres,
      step,
    };
    button.setPointerCapture(event.pointerId);
  }

  private moveDrag(event: PointerEvent, button: HTMLElement): void {
    const drag = this.drag;
    if (drag === null || drag.pointer !== event.pointerId) {
      return;
    }
    const dx = event.clientX - drag.startX;
    if (!drag.moving) {
      if (Math.abs(dx) < DRAG_THRESHOLD) {
        return;
      }
      drag.moving = true;
      this.options.dropdown.close();
      this.row.classList.add("is-dragging");
      button.classList.add("is-dragged");
    }
    button.style.transform = `translateX(${dx}px)`;
    if (button.classList.contains("is-active")) {
      this.glide.style.translate = `${dx}px 0`;
    }

    const centre = (drag.centres[drag.from] ?? 0) + dx;
    let to = drag.from;
    drag.centres.forEach((c, i) => {
      if (i < drag.from && centre < c) {
        to = Math.min(to, i);
      } else if (i > drag.from && centre > c) {
        to = Math.max(to, i);
      }
    });
    drag.to = to;
    // Make room where the icon would land.
    drag.buttons.forEach((child, i) => {
      if (child === button) {
        return;
      }
      let shift = 0;
      if (i >= to && i < drag.from) {
        shift = drag.step;
      } else if (i <= to && i > drag.from) {
        shift = -drag.step;
      }
      child.style.transform = shift === 0 ? "" : `translateX(${shift}px)`;
    });
  }

  private endDrag(event: PointerEvent, button: HTMLElement, drop: boolean): void {
    const drag = this.drag;
    if (drag === null || drag.pointer !== event.pointerId) {
      return;
    }
    this.drag = null;
    if (button.hasPointerCapture(event.pointerId)) {
      button.releasePointerCapture(event.pointerId);
    }
    if (!drag.moving) {
      // Show what changed during the press, once its click is through:
      // moving the icon before that would lose the click.
      this.redrawLater(0);
      return;
    }
    this.row.classList.remove("is-dragging");
    button.classList.remove("is-dragged");
    for (const child of drag.buttons) {
      child.style.transform = "";
    }
    this.glide.style.translate = "";
    this.dropped = drop;
    // The click that ends a drag may never come, so do not keep blocking.
    setTimeout(() => {
      this.dropped = false;
    }, 0);

    const command = drop ? dropCommand(this.items, drag.id, drag.to) : null;
    if (command !== null) {
      // Move the icon now; Rust confirms the new order a moment later.
      const others = drag.buttons.filter((child) => child !== button);
      this.row.insertBefore(button, others[drag.to] ?? null);
      this.options.onCommand(command);
    }
    // This also undoes a drop Rust refused.
    this.redrawLater(DROP_SETTLE);
  }

  /** Redraws the row from what Rust last sent, unless an icon is held then. */
  private redrawLater(delay: number): void {
    setTimeout(() => {
      if (this.drag === null) {
        this.renderRow();
      }
    }, delay);
  }
}

/**
 * Puts the app's icon into `art`, or a pastel letter while it loads, and
 * asks for the icon if there is none yet; `onLoad` is called when it
 * arrives.
 */
export function fillAppArt(
  art: HTMLElement,
  app: { id: string; name: string },
  icons: IconCache,
  onLoad: (id: string) => void,
): void {
  const icon = icons.get(app.id);
  if (typeof icon !== "string") {
    icons.request(app.id, onLoad);
  }
  const key = icon === null || icon === undefined ? `letter:${app.name}` : app.id;
  if (art.dataset.icon === key) {
    return;
  }
  art.dataset.icon = key;
  if (typeof icon === "string") {
    const img = document.createElement("img");
    img.alt = "";
    img.decoding = "async";
    img.draggable = false;
    img.src = icon;
    art.replaceChildren(img);
    art.classList.remove("is-letter");
  } else {
    art.replaceChildren(placeholderLetter(app.name));
    art.classList.add("is-letter");
    art.style.setProperty("--app-hue", String(placeholderHue(app.id)));
  }
}

function divider(): HTMLElement {
  const sep = element("span", "sep");
  sep.setAttribute("aria-hidden", "true");
  return sep;
}

/** Describes what the previews of `item` show, to skip rebuilding them needlessly. */
function previewSignature(item: TaskbarItem): string {
  return JSON.stringify(["previews", item.name, item.app?.windows ?? null]);
}
