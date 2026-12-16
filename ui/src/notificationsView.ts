import { button, element } from "./dom";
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

/**
 * The notifications waiting in Windows' notification center, in the
 * clock's dropdown. A click opens the app one came from, and each can be
 * dismissed, or all of them at once. They are read only while they show.
 */
export class NotificationsView {
  /** Called when there is something else to show. */
  onChange: () => void = () => {};
  private readonly calls: SystemCalls;
  private readonly onTool: (tool: SystemTool) => void;
  private readonly onOpened: () => void;
  private payload: NotificationsPayload | null = null;
  private list: HTMLElement | null = null;
  private timer: ReturnType<typeof setTimeout> | undefined;
  private showing = false;
  /** Only the latest reading counts. */
  private reading = 0;

  /**
   * @param onTool opens Windows' own settings.
   * @param onOpened called when a notification is opened.
   */
  constructor(calls: SystemCalls, onTool: (tool: SystemTool) => void, onOpened: () => void) {
    this.calls = calls;
    this.onTool = onTool;
    this.onOpened = onOpened;
  }

  /** How far the list is scrolled. */
  get scrolled(): number {
    return this.list?.scrollTop ?? 0;
  }

  /** Reads the notifications, again and again until {@link stop}. */
  start(): void {
    this.showing = true;
    this.read(false);
  }

  stop(): void {
    this.showing = false;
    this.reading++;
    this.payload = null;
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
          this.payload = payload;
          this.onChange();
        }
      })
      .catch(logFailure("notifications_state"))
      .finally(() => {
        if (this.showing && reading === this.reading) {
          this.timer = setTimeout(() => this.read(false), READ_INTERVAL);
        }
      });
  }

  /** Describes what {@link fill} would show. */
  signature(): string {
    return JSON.stringify(this.payload);
  }

  /** Adds the notifications to `el`, with the list scrolled to `scrolled`. */
  fill(el: HTMLElement, scrolled: number): void {
    this.list = null;
    const payload = this.payload;
    if (payload === null) {
      return;
    }
    const head = element("div", "cap-row", el);
    element("span", "", head).textContent = "Notifications";
    const action = (text: string, onClick: () => void): void => {
      const entry = button("", head);
      entry.textContent = text;
      entry.addEventListener("click", onClick);
    };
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
      this.onOpened();
    });
  }

  /** Dismisses one notification, or all of them. They go from the list at once. */
  private dismiss(id: number | null): void {
    if (this.payload !== null) {
      const list = id === null ? [] : this.payload.list.filter((entry) => entry.id !== id);
      this.payload = { ...this.payload, list };
      this.onChange();
    }
    // A reading on its way would bring the dismissed ones back.
    this.reading += 1;
    this.calls
      .dismiss(id)
      .catch(logFailure("dismiss_notification"))
      .finally(() => this.read(false));
  }
}
