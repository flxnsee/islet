import {
  type AppsCommand,
  type IconCache,
  type PinnedApp,
  type RunningApp,
  type TaskbarItem,
  attentionWindow,
  clampWindow,
  dropCommand,
  findApp,
  findItem,
  itemTooltip,
  placeholderHue,
  placeholderLetter,
  taskbarItems,
  windowSubtitle,
  windowTitle,
} from "./apps";

const ICONS = {
  back: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M15.4 5 8.4 12l7 7-1.4 1.4L5.6 12l8.4-8.4z"/></svg>',
  previous:
    '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M14.6 6 9 12l5.6 6-1.4 1.4L6.2 12l7-7.4z"/></svg>',
  next: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9.4 6 15 12l-5.6 6 1.4 1.4 7-7.4-7-7.4z"/></svg>',
  minimize: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 17h14v2H5z"/></svg>',
  restore:
    '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 6h12v12H6zm2 2v8h8V8z"/></svg>',
  close:
    '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6.4 5 12 10.6 17.6 5 19 6.4 13.4 12l5.6 5.6-1.4 1.4-5.6-5.6L6.4 19 5 17.6 10.6 12 5 6.4z"/></svg>',
  pin: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M8 3h8v2h-1v5l3 3v2h-5v5l-1 1-1-1v-5H6v-2l3-3V5H8z"/></svg>',
  unpin:
    '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M8 3h8v2h-1v5l3 3v2h-5v5l-1 1-1-1v-5H6v-2l3-3V5H8z" opacity=".45"/><path d="M3.4 2 22 20.6 20.6 22 2 3.4z"/></svg>',
} as const;

/** How far the pointer moves before a press on an icon becomes a drag. */
const DRAG_THRESHOLD = 5;

/** How long after a drop the row is redrawn from what Rust last sent. */
const DROP_SETTLE = 400;

function element<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  className: string,
  parent: HTMLElement,
): HTMLElementTagNameMap[K] {
  const el = document.createElement(tag);
  el.className = className;
  parent.append(el);
  return el;
}

function setText(el: HTMLElement, text: string): void {
  if (el.textContent !== text) {
    el.textContent = text;
  }
}

function setLabel(el: HTMLElement, label: string): void {
  if (el.getAttribute("aria-label") !== label) {
    el.setAttribute("aria-label", label);
    el.title = label;
  }
}

/** An icon being dragged along the row. */
interface Drag {
  id: string;
  pointer: number;
  startX: number;
  /** The icon's position in the row when the drag started. */
  from: number;
  /** Where it would land if dropped now. */
  to: number;
  /** Whether the pointer moved far enough to count as a drag. */
  moving: boolean;
  /** The centre of each icon when the drag started. */
  centres: number[];
  /** Distance between neighbouring icons. */
  step: number;
}

/** What the view needs from the rest of the island. */
export interface AppsViewOptions {
  /** Sends a command to Rust. */
  onCommand: (command: AppsCommand) => void;
  /** Called after the user picked a window, so the pill can close. */
  onDone: () => void;
  icons: IconCache;
}

/**
 * The pinned and running apps inside the pill.
 *
 * The expanded pill's apps page shows a row of app icons: pinned apps
 * first, then running apps. A click works like a click on a taskbar
 * button: it starts a pinned app that is not running, switches to an app,
 * minimizes it if it is already in front, or moves on to its next window.
 * A middle or Shift click opens a new window. Icons can be dragged to
 * reorder the pins, and a running app dragged among them is pinned.
 *
 * A right click opens the app's windows one at a time, with buttons to
 * switch, minimize or restore, close, pin or unpin, and open a new window.
 * The banner pops up when an app asks for attention.
 *
 * App buttons are kept and reused by app, so a title change only touches
 * a tooltip, and icons are loaded once per app.
 */
export class AppsView {
  private readonly pill: HTMLElement;
  private readonly options: AppsViewOptions;
  private readonly row: HTMLElement;
  private readonly empty: HTMLElement;
  private readonly sheet: HTMLElement;
  private readonly sheetIcon: HTMLButtonElement;
  private readonly sheetTitle: HTMLElement;
  private readonly sheetSubtitle: HTMLElement;
  private readonly sheetPrevious: HTMLButtonElement;
  private readonly sheetNext: HTMLButtonElement;
  private readonly sheetToggle: HTMLButtonElement;
  private readonly sheetClose: HTMLButtonElement;
  private readonly sheetPin: HTMLButtonElement;
  private readonly bannerIcon: HTMLElement;
  private readonly bannerName: HTMLElement;
  private readonly buttons = new Map<string, HTMLButtonElement>();
  private apps: RunningApp[] = [];
  private items: TaskbarItem[] = [];
  /** The app whose windows the sheet shows, or `null` for the row. */
  private sheetApp: string | null = null;
  private sheetIndex = 0;
  private alertApp: string | null = null;
  private drag: Drag | null = null;
  /** Set by a drop, so the click that follows it does nothing. */
  private dropped = false;

  /**
   * @param pill the pill element; the view adds itself as a child.
   */
  constructor(pill: HTMLElement, options: AppsViewOptions) {
    this.pill = pill;
    this.options = options;
    const root = element("div", "apps", pill);

    const full = element("div", "apps-full", root);
    this.row = element("div", "apps-row", full);
    this.row.setAttribute("role", "toolbar");
    this.row.setAttribute("aria-label", "Apps");
    this.empty = element("div", "apps-empty", full);
    this.empty.textContent = "No open windows";

    this.sheet = element("div", "apps-sheet", full);
    this.sheet.hidden = true;
    this.button(this.sheet, "Back to apps", ICONS.back, () => this.showRow());
    this.sheetIcon = element("button", "app-art sheet-art", this.sheet);
    this.sheetIcon.type = "button";
    this.sheetIcon.addEventListener("click", (event) => {
      event.stopPropagation();
      this.launchSheetApp();
    });
    const text = element("button", "sheet-text", this.sheet);
    text.type = "button";
    text.addEventListener("click", (event) => {
      event.stopPropagation();
      const window = this.sheetWindow();
      if (window !== undefined) {
        this.options.onCommand({ type: "activate", window: window.id });
        this.done();
      } else {
        this.launchSheetApp();
      }
    });
    this.sheetTitle = element("span", "sheet-title", text);
    this.sheetSubtitle = element("span", "sheet-subtitle", text);
    const controls = element("div", "sheet-controls", this.sheet);
    this.sheetPrevious = this.button(controls, "Previous window", ICONS.previous, () =>
      this.stepWindow(-1),
    );
    this.sheetNext = this.button(controls, "Next window", ICONS.next, () => this.stepWindow(1));
    this.sheetToggle = this.button(controls, "Minimize", ICONS.minimize, () => {
      const window = this.sheetWindow();
      if (window === undefined) {
        return;
      }
      if (window.minimized) {
        this.options.onCommand({ type: "activate", window: window.id });
        this.done();
      } else {
        this.options.onCommand({ type: "minimize", window: window.id });
      }
    });
    this.sheetClose = this.button(controls, "Close window", ICONS.close, () => {
      const window = this.sheetWindow();
      if (window !== undefined) {
        this.options.onCommand({ type: "close", window: window.id });
      }
    });
    this.sheetPin = this.button(controls, "Pin", ICONS.pin, () => {
      const item = this.sheetItem();
      if (item !== undefined) {
        this.options.onCommand({ type: item.pinned ? "unpin" : "pin", app: item.id });
      }
    });

    const banner = element("div", "apps-banner", root);
    banner.setAttribute("role", "status");
    this.bannerIcon = element("div", "app-art banner-art", banner);
    this.bannerName = element("span", "apps-banner-name", banner);
    element("span", "apps-banner-text", banner).textContent = "needs you";
  }

  /**
   * Shows the pinned and running apps, keeping the sheet open while its
   * app is still in the row.
   */
  render(apps: RunningApp[], pins: PinnedApp[]): void {
    this.apps = apps;
    this.items = taskbarItems(pins, apps);
    // Rebuilding the row mid-drag would drop the icon under the pointer.
    if (this.drag === null) {
      this.renderRow();
    }
    if (this.sheetApp !== null && findItem(this.items, this.sheetApp) === undefined) {
      this.showRow();
    } else {
      this.renderSheet();
    }
  }

  /** Goes back from an app's windows to the row of apps. */
  showRow(): void {
    this.sheetApp = null;
    this.row.hidden = false;
    this.sheet.hidden = true;
    this.empty.hidden = this.items.length > 0;
  }

  /** Fills the popup for `appId`, which just asked for attention. */
  setAlert(appId: string): boolean {
    const app = findApp(this.apps, appId);
    if (app === undefined) {
      return false;
    }
    this.alertApp = appId;
    this.fillArt(this.bannerIcon, app);
    setText(this.bannerName, app.name);
    return true;
  }

  /** Switches to the window that asked for attention in the popup. */
  openAlert(): void {
    const app = this.alertApp === null ? undefined : findApp(this.apps, this.alertApp);
    const window = app === undefined ? undefined : attentionWindow(app);
    if (window !== undefined) {
      this.options.onCommand({ type: "activate", window: window.id });
    }
  }

  private renderRow(): void {
    const seen = new Set<string>();
    const order: HTMLButtonElement[] = [];
    for (const item of this.items) {
      seen.add(item.id);
      let button = this.buttons.get(item.id);
      if (button === undefined) {
        button = this.appButton(item.id);
        this.buttons.set(item.id, button);
      }
      this.updateButton(button, item);
      order.push(button);
    }
    for (const [id, button] of this.buttons) {
      if (!seen.has(id)) {
        button.remove();
        this.buttons.delete(id);
      }
    }
    // Only move nodes when the order changed, so hover states survive.
    const current = [...this.row.children];
    if (current.length !== order.length || order.some((button, i) => current[i] !== button)) {
      this.row.replaceChildren(...order);
    }
    this.empty.hidden = this.items.length > 0 || this.sheetApp !== null;
  }

  private appButton(id: string): HTMLButtonElement {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "app-button";
    button.dataset.app = id;
    element("div", "app-art", button);
    element("i", "app-indicator", button);
    button.addEventListener("click", (event) => {
      event.stopPropagation();
      if (this.dropped) {
        this.dropped = false;
        return;
      }
      // Shift and click opens a new window, as on the taskbar.
      this.options.onCommand({ type: event.shiftKey ? "launch" : "click", app: id });
      this.done();
    });
    button.addEventListener("auxclick", (event) => {
      if (event.button === 1) {
        event.stopPropagation();
        this.options.onCommand({ type: "launch", app: id });
        this.done();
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
      event.stopPropagation();
      this.openSheet(id);
    });
    button.addEventListener("pointerdown", (event) => this.startDrag(event, id, button));
    button.addEventListener("pointermove", (event) => this.moveDrag(event, button));
    button.addEventListener("pointerup", (event) => this.endDrag(event, button, true));
    button.addEventListener("pointercancel", (event) => this.endDrag(event, button, false));
    return button;
  }

  private updateButton(button: HTMLButtonElement, item: TaskbarItem): void {
    const tooltip = itemTooltip(item);
    if (button.title !== tooltip) {
      button.title = tooltip;
      button.setAttribute("aria-label", tooltip);
    }
    const app = item.app;
    button.classList.toggle("is-pinned", item.pinned);
    button.classList.toggle("is-running", app !== null);
    button.classList.toggle("is-active", app?.active ?? false);
    button.classList.toggle("is-attention", app?.attention ?? false);
    button.classList.toggle("is-group", (app?.windows.length ?? 0) > 1);
    const art = button.firstElementChild;
    if (art instanceof HTMLElement) {
      this.fillArt(art, item);
    }
  }

  /** Puts the app's icon, or a letter until it loads, into `art`. */
  private fillArt(art: HTMLElement, app: { id: string; name: string }): void {
    const icon = this.options.icons.get(app.id);
    const key = icon ?? `letter:${app.name}`;
    if (art.dataset.key === key) {
      return;
    }
    art.dataset.key = key;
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
    if (icon === undefined) {
      this.options.icons.request(app.id, () => this.iconLoaded(app.id));
    }
  }

  private iconLoaded(id: string): void {
    const item = findItem(this.items, id);
    if (item !== undefined) {
      const art = this.buttons.get(id)?.firstElementChild;
      if (art instanceof HTMLElement) {
        this.fillArt(art, item);
      }
      if (this.sheetApp === id) {
        this.fillArt(this.sheetIcon, item);
      }
    }
    const app = findApp(this.apps, id);
    if (app !== undefined && this.alertApp === id) {
      this.fillArt(this.bannerIcon, app);
    }
  }

  private startDrag(event: PointerEvent, id: string, button: HTMLButtonElement): void {
    if (event.button !== 0 || this.drag !== null) {
      return;
    }
    const buttons = [...this.row.children] as HTMLElement[];
    const from = buttons.indexOf(button);
    if (from === -1) {
      return;
    }
    const centres = buttons.map((b) => {
      const rect = b.getBoundingClientRect();
      return rect.left + rect.width / 2;
    });
    const step =
      centres.length > 1
        ? ((centres.at(-1) ?? 0) - (centres[0] ?? 0)) / (centres.length - 1)
        : button.getBoundingClientRect().width;
    this.drag = {
      id,
      pointer: event.pointerId,
      startX: event.clientX,
      from,
      to: from,
      moving: false,
      centres,
      step,
    };
    button.setPointerCapture(event.pointerId);
  }

  private moveDrag(event: PointerEvent, button: HTMLButtonElement): void {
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
      this.row.classList.add("is-dragging");
      button.classList.add("is-dragged");
    }
    button.style.transform = `translateX(${dx}px)`;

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
    [...this.row.children].forEach((child, i) => {
      if (child === button || !(child instanceof HTMLElement)) {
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

  private endDrag(event: PointerEvent, button: HTMLButtonElement, drop: boolean): void {
    const drag = this.drag;
    if (drag === null || drag.pointer !== event.pointerId) {
      return;
    }
    this.drag = null;
    if (button.hasPointerCapture(event.pointerId)) {
      button.releasePointerCapture(event.pointerId);
    }
    if (!drag.moving) {
      return;
    }
    // Put everything back without animating, then show the new order.
    this.row.classList.remove("is-dragging");
    button.classList.remove("is-dragged");
    for (const child of this.row.children) {
      if (child instanceof HTMLElement) {
        child.style.transform = "";
      }
    }
    this.dropped = drop;
    // The click that ends a drag may never come, so do not keep blocking.
    setTimeout(() => {
      this.dropped = false;
    }, 0);

    const command = drop ? dropCommand(this.items, drag.id, drag.to) : null;
    if (command !== null) {
      // Move the icon now; Rust confirms the new order a moment later.
      const others = [...this.row.children].filter((child) => child !== button);
      this.row.insertBefore(button, others[drag.to] ?? null);
      this.options.onCommand(command);
    }
    // Redraw from what Rust sent, which undoes a drop it refused.
    setTimeout(() => {
      if (this.drag === null) {
        this.renderRow();
      }
    }, DROP_SETTLE);
  }

  private openSheet(id: string): void {
    const item = findItem(this.items, id);
    if (item === undefined) {
      return;
    }
    this.sheetApp = id;
    const active = item.app?.windows.findIndex((window) => window.active) ?? -1;
    this.sheetIndex = active === -1 ? 0 : active;
    this.row.hidden = true;
    this.empty.hidden = true;
    this.sheet.hidden = false;
    this.renderSheet();
  }

  private renderSheet(): void {
    const item = this.sheetItem();
    if (item === undefined) {
      return;
    }
    this.fillArt(this.sheetIcon, item);
    setLabel(this.sheetIcon, item.app === null ? `Open ${item.name}` : "New window");
    setLabel(this.sheetPin, item.pinned ? "Unpin" : "Pin");
    const pinIcon = item.pinned ? ICONS.unpin : ICONS.pin;
    if (this.sheetPin.dataset.icon !== pinIcon) {
      this.sheetPin.dataset.icon = pinIcon;
      this.sheetPin.innerHTML = pinIcon;
    }

    const app = item.app;
    if (app === null) {
      setText(this.sheetTitle, item.name);
      setText(this.sheetSubtitle, "Pinned · Not running");
      this.sheetTitle.title = item.name;
      this.sheetPrevious.hidden = true;
      this.sheetNext.hidden = true;
      this.sheetToggle.hidden = true;
      this.sheetClose.hidden = true;
      return;
    }
    this.sheetIndex = clampWindow(app, this.sheetIndex);
    const window = app.windows[this.sheetIndex];
    if (window === undefined) {
      return;
    }
    setText(this.sheetTitle, windowTitle(app, window));
    setText(this.sheetSubtitle, windowSubtitle(app, this.sheetIndex));
    this.sheetTitle.title = window.title;
    const single = app.windows.length < 2;
    this.sheetPrevious.hidden = single;
    this.sheetNext.hidden = single;
    this.sheetToggle.hidden = false;
    this.sheetClose.hidden = false;
    this.sheetPrevious.disabled = this.sheetIndex === 0;
    this.sheetNext.disabled = this.sheetIndex === app.windows.length - 1;
    const label = window.minimized ? "Restore" : "Minimize";
    if (this.sheetToggle.getAttribute("aria-label") !== label) {
      setLabel(this.sheetToggle, label);
      this.sheetToggle.innerHTML = window.minimized ? ICONS.restore : ICONS.minimize;
    }
  }

  private sheetItem(): TaskbarItem | undefined {
    return this.sheetApp === null ? undefined : findItem(this.items, this.sheetApp);
  }

  private sheetWindow() {
    const app = this.sheetItem()?.app;
    return app === null || app === undefined
      ? undefined
      : app.windows[clampWindow(app, this.sheetIndex)];
  }

  private launchSheetApp(): void {
    const item = this.sheetItem();
    if (item !== undefined) {
      this.options.onCommand({ type: "launch", app: item.id });
      this.done();
    }
  }

  private stepWindow(step: number): void {
    this.sheetIndex += step;
    this.renderSheet();
  }

  private done(): void {
    this.showRow();
    this.options.onDone();
  }

  private button(
    parent: HTMLElement,
    label: string,
    icon: string,
    onClick: () => void,
  ): HTMLButtonElement {
    const btn = element("button", "apps-control", parent);
    btn.type = "button";
    setLabel(btn, label);
    btn.innerHTML = icon;
    btn.addEventListener("click", (event) => {
      // The pill itself toggles on click; a button press must not.
      event.stopPropagation();
      onClick();
    });
    return btn;
  }

  /** Marks the pill while any app asks for attention. */
  setAttention(any: boolean): void {
    if (any) {
      this.pill.dataset.attention = "";
    } else {
      delete this.pill.dataset.attention;
    }
  }
}
