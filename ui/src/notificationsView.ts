import { button, element } from "./dom";
import type { Dropdown } from "./dropdown";
import { icon } from "./icons";
import {
  type Notification,
  type NotificationsPayload,
  type SystemCalls,
  type SystemTool,
  logFailure,
} from "./system";

/**
 * How often the notifications are read again while they show. Windows
 * tells only packaged apps when one comes.
 */
const READ_INTERVAL = 5000;

/** The dropdown key of the notifications. */
const NOTES = "notes";

/**
 * The bell before the clock and its panel: the notifications waiting in
 * Windows' notification center. A click opens the app one came from, and
 * each can be dismissed, or all of them at once. They are read only while
 * the panel is open; a dot on the bell says a new one came since.
 */
export class NotificationsView {
  private readonly opener: HTMLElement;
  private readonly dropdown: Dropdown;
  private readonly calls: SystemCalls;
  private readonly onTool: (tool: SystemTool) => void;
  private payload: NotificationsPayload | null = null;
  private list: HTMLElement | null = null;
  private timer: ReturnType<typeof setTimeout> | undefined;
  private showing = false;
  /** Only the latest reading counts. */
  private reading = 0;
  private newest: number | null = null;
  private missing = false;
  private readFailed = false;

  /**
   * @param opener the bell button.
   * @param onTool opens Windows' own settings.
   */
  constructor(
    opener: HTMLElement,
    dropdown: Dropdown,
    calls: SystemCalls,
    onTool: (tool: SystemTool) => void,
  ) {
    this.opener = opener;
    this.dropdown = dropdown;
    this.calls = calls;
    this.onTool = onTool;
    opener.innerHTML = icon("bell");
    opener.dataset.tip = "Notifications";
    this.setNew(false);
    opener.addEventListener("click", () => this.toggle());
  }

  /** Whether the bell shows. */
  setShown(shown: boolean): void {
    this.opener.hidden = !shown;
    if (!shown && this.dropdown.key === NOTES) {
      this.dropdown.close();
    }
  }

  /** Keep the dot until a panel actually displays this notification. */
  markNew(id: number): void {
    this.newest = id;
    this.missing = false;
    this.setNew(true);
    if (this.showing) this.read(false);
  }

  private setNew(fresh: boolean): void {
    this.opener.classList.toggle("has-new", fresh);
    this.opener.setAttribute("aria-label", fresh ? "Notifications, new ones came" : "Notifications");
  }

  private toggle(): void {
    if (this.dropdown.key === NOTES) {
      this.dropdown.close();
      return;
    }
    this.dropdown.open(NOTES, this.opener, this.signature(), (el) => this.fill(el), {
      onClose: () => this.stop(),
    });
    this.start();
  }

  /** Redraws the open panel if what it shows changed. */
  private refresh(): void {
    if (this.dropdown.key === NOTES) {
      this.dropdown.refresh(this.signature(), (el) => this.fill(el));
    }
  }

  /** Reads the notifications, again and again until {@link stop}. */
  private start(): void {
    this.showing = true;
    this.read(false);
  }

  private stop(): void {
    this.showing = false;
    this.reading++;
    this.payload = null;
    this.readFailed = false;
    this.list = null;
    clearTimeout(this.timer);
  }

  private read(ask: boolean): void {
    if (!this.showing) return;
    clearTimeout(this.timer);
    const reading = ++this.reading;
    this.calls
      .notifications(ask)
      .then((payload) => {
        if (reading === this.reading) {
          this.readFailed = false;
          this.payload = payload;
          this.refresh();
          if (this.newest !== null && payload.access === "allowed") {
            // A partial list may lag the banner. Confirm absence on the next poll.
            if (payload.list.length === 0 || this.missing || payload.list.some((n) => n.id === this.newest)) {
              this.newest = null;
              this.setNew(false);
            } else {
              this.missing = true;
            }
          }
        }
      })
      .catch((err: unknown) => {
        if (reading !== this.reading) return;
        this.readFailed = true;
        this.refresh();
        logFailure("notifications_state")(err);
      })
      .finally(() => {
        if (this.showing && reading === this.reading) {
          this.timer = setTimeout(() => this.read(false), READ_INTERVAL);
        }
      });
  }

  /** Describes what {@link fill} would show. */
  private signature(): string {
    return JSON.stringify([this.payload, this.readFailed]);
  }

  /** Fills the panel. A redraw keeps the list where it was scrolled to. */
  private fill(el: HTMLElement): void {
    const scrolled = this.list?.scrollTop ?? 0;
    this.list = null;
    const head = element("div", "cap-row notes-head", el);
    element("span", "", head).textContent = "Notifications";
    const payload = this.payload;
    const action = (text: string, onClick: () => void): void => {
      const entry = button("", head);
      entry.textContent = text;
      entry.addEventListener("click", onClick);
    };
    if (this.readFailed) {
      action("Retry", () => this.read(false));
      element("div", "empty", el).textContent = "Could not read notifications";
      return;
    }
    if (payload === null) return;
    if (payload.access === "unasked") {
      action("Show them here", () => this.read(true));
      return;
    }
    if (payload.access === "denied") {
      action("Turned off in Windows", () => this.onTool("notificationSettings"));
      return;
    }
    if (payload.list.length === 0) {
      element("div", "empty", el).textContent = "Nothing new";
      return;
    }
    action("Clear all", () => this.dismiss(null));
    const list = element("div", "notes", el);
    for (const notification of payload.list) {
      this.fillNote(list, notification);
    }
    list.scrollTop = scrolled;
    this.list = list;
  }

  private fillNote(list: HTMLElement, notification: Notification): void {
    const note = element("div", "note", list);
    note.setAttribute("role", "button");
    note.title = notification.appName;
    const art = element("div", "app-art", note);
    if (notification.image !== null) {
      const img = element("img", "", art);
      img.alt = "";
      img.src = notification.image;
    } else {
      art.innerHTML = icon("bell");
    }
    const text = element("div", "", note);
    element("b", "", text).textContent = notification.title || notification.appName;
    if (notification.text !== "") {
      element("p", "", text).textContent = notification.text;
    }
    const dismiss = button("x", note);
    dismiss.innerHTML = icon("close");
    dismiss.setAttribute("aria-label", "Dismiss");
    dismiss.addEventListener("click", (event) => {
      event.stopPropagation();
      this.dismiss(notification.id);
    });
    note.addEventListener("click", () => {
      this.calls.openNotification(notification.id).catch(logFailure("open_notification"));
      this.dropdown.close();
    });
  }

  /** Dismisses one notification, or all of them. They go from the list at once. */
  private dismiss(id: number | null): void {
    if (this.payload !== null) {
      const list = id === null ? [] : this.payload.list.filter((entry) => entry.id !== id);
      this.payload = { ...this.payload, list };
      this.refresh();
    }
    // A reading on its way would bring the dismissed ones back.
    this.reading += 1;
    this.calls
      .dismiss(id)
      .catch(logFailure("dismiss_notification"))
      .finally(() => this.read(false));
  }
}
