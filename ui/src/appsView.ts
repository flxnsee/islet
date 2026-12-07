import {
  type AppsCommand,
  type IconCache,
  type RunningApp,
  appTooltip,
  attentionWindow,
  clampWindow,
  findApp,
  placeholderHue,
  placeholderLetter,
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
} as const;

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

/** What the view needs from the rest of the island. */
export interface AppsViewOptions {
  /** Sends a command to Rust. */
  onCommand: (command: AppsCommand) => void;
  /** Called after the user picked a window, so the pill can close. */
  onDone: () => void;
  icons: IconCache;
}

/**
 * The running apps inside the pill.
 *
 * The expanded pill's apps page shows a row of app icons. A click works
 * like a click on a taskbar button: it switches to the app, minimizes it
 * if it is already in front, or moves on to its next window. A right
 * click opens the app's windows one at a time, with buttons to switch,
 * minimize or restore, and close. The banner pops up when an app asks for
 * attention.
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
  private readonly sheetIcon: HTMLElement;
  private readonly sheetTitle: HTMLElement;
  private readonly sheetSubtitle: HTMLElement;
  private readonly sheetPrevious: HTMLButtonElement;
  private readonly sheetNext: HTMLButtonElement;
  private readonly sheetToggle: HTMLButtonElement;
  private readonly bannerIcon: HTMLElement;
  private readonly bannerName: HTMLElement;
  private readonly buttons = new Map<string, HTMLButtonElement>();
  private apps: RunningApp[] = [];
  /** The app whose windows the sheet shows, or `null` for the row. */
  private sheetApp: string | null = null;
  private sheetIndex = 0;
  private alertApp: string | null = null;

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
    this.row.setAttribute("aria-label", "Running apps");
    this.empty = element("div", "apps-empty", full);
    this.empty.textContent = "No open windows";

    this.sheet = element("div", "apps-sheet", full);
    this.sheet.hidden = true;
    this.button(this.sheet, "Back to apps", ICONS.back, () => this.showRow());
    this.sheetIcon = element("div", "app-art sheet-art", this.sheet);
    const text = element("button", "sheet-text", this.sheet);
    text.type = "button";
    text.setAttribute("aria-label", "Switch to this window");
    text.addEventListener("click", (event) => {
      event.stopPropagation();
      const window = this.sheetWindow();
      if (window !== undefined) {
        this.options.onCommand({ type: "activate", window: window.id });
        this.done();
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
    this.button(controls, "Close window", ICONS.close, () => {
      const window = this.sheetWindow();
      if (window !== undefined) {
        this.options.onCommand({ type: "close", window: window.id });
      }
    });

    const banner = element("div", "apps-banner", root);
    banner.setAttribute("role", "status");
    this.bannerIcon = element("div", "app-art banner-art", banner);
    this.bannerName = element("span", "apps-banner-name", banner);
    element("span", "apps-banner-text", banner).textContent = "needs you";
  }

  /** Shows `apps`, keeping the sheet open while its app runs. */
  render(apps: RunningApp[]): void {
    this.apps = apps;
    this.renderRow();
    if (this.sheetApp !== null && findApp(apps, this.sheetApp) === undefined) {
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
    this.empty.hidden = this.apps.length > 0;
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
    for (const app of this.apps) {
      seen.add(app.id);
      let button = this.buttons.get(app.id);
      if (button === undefined) {
        button = this.appButton(app.id);
        this.buttons.set(app.id, button);
      }
      this.updateButton(button, app);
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
    this.empty.hidden = this.apps.length > 0 || this.sheetApp !== null;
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
      this.options.onCommand({ type: "click", app: id });
      this.done();
    });
    button.addEventListener("contextmenu", (event) => {
      event.preventDefault();
      event.stopPropagation();
      this.openSheet(id);
    });
    return button;
  }

  private updateButton(button: HTMLButtonElement, app: RunningApp): void {
    const tooltip = appTooltip(app);
    if (button.title !== tooltip) {
      button.title = tooltip;
      button.setAttribute("aria-label", tooltip);
    }
    button.classList.toggle("is-active", app.active);
    button.classList.toggle("is-attention", app.attention);
    button.classList.toggle("is-group", app.windows.length > 1);
    const art = button.firstElementChild;
    if (art instanceof HTMLElement) {
      this.fillArt(art, app);
    }
  }

  /** Puts the app's icon, or a letter until it loads, into `art`. */
  private fillArt(art: HTMLElement, app: RunningApp): void {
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
    const app = findApp(this.apps, id);
    if (app === undefined) {
      return;
    }
    const button = this.buttons.get(id);
    const art = button?.firstElementChild;
    if (art instanceof HTMLElement) {
      this.fillArt(art, app);
    }
    if (this.sheetApp === id) {
      this.fillArt(this.sheetIcon, app);
    }
    if (this.alertApp === id) {
      this.fillArt(this.bannerIcon, app);
    }
  }

  private openSheet(id: string): void {
    const app = findApp(this.apps, id);
    if (app === undefined) {
      return;
    }
    this.sheetApp = id;
    const active = app.windows.findIndex((window) => window.active);
    this.sheetIndex = active === -1 ? 0 : active;
    this.row.hidden = true;
    this.empty.hidden = true;
    this.sheet.hidden = false;
    this.renderSheet();
  }

  private renderSheet(): void {
    const app = this.sheetApp === null ? undefined : findApp(this.apps, this.sheetApp);
    if (app === undefined) {
      return;
    }
    this.sheetIndex = clampWindow(app, this.sheetIndex);
    const window = app.windows[this.sheetIndex];
    if (window === undefined) {
      return;
    }
    this.fillArt(this.sheetIcon, app);
    setText(this.sheetTitle, windowTitle(app, window));
    setText(this.sheetSubtitle, windowSubtitle(app, this.sheetIndex));
    this.sheetTitle.title = window.title;
    const single = app.windows.length < 2;
    this.sheetPrevious.hidden = single;
    this.sheetNext.hidden = single;
    this.sheetPrevious.disabled = this.sheetIndex === 0;
    this.sheetNext.disabled = this.sheetIndex === app.windows.length - 1;
    const label = window.minimized ? "Restore" : "Minimize";
    if (this.sheetToggle.getAttribute("aria-label") !== label) {
      this.sheetToggle.setAttribute("aria-label", label);
      this.sheetToggle.innerHTML = window.minimized ? ICONS.restore : ICONS.minimize;
    }
  }

  private sheetWindow() {
    const app = this.sheetApp === null ? undefined : findApp(this.apps, this.sheetApp);
    return app?.windows[clampWindow(app, this.sheetIndex)];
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
    btn.setAttribute("aria-label", label);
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
