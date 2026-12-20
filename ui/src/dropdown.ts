import { atBottom, layoutRect } from "./hitArea";
import { OUT, animate } from "./motion";

/** Space between the line and a dropdown. */
const GAP = 8;

/** Space kept between a dropdown and the edges of the window. */
const EDGE = 8;

/**
 * How long the pointer may be outside the island before an open dropdown
 * closes. The window never takes focus, so a click on another app does
 * not reach it; leaving is the signal instead, with time to come back.
 */
const LEAVE_DELAY = 700;

/**
 * How long the pointer may be away from a hover dropdown and the item that
 * opened it before it closes: long enough to cross the gap between them.
 */
const HOVER_LEAVE_DELAY = 400;

/** How a dropdown behaves while open. */
export interface DropdownOptions {
  /** Called once when it closes, or when another dropdown replaces it. */
  onClose?: () => void;
  /**
   * Stays open when the pointer leaves the island, for a dropdown that is
   * typed into rather than pointed at.
   */
  stayOnLeave?: boolean;
  /**
   * Closes soon after the pointer leaves both the dropdown and the item
   * that opened it, for a dropdown that opened on hover.
   */
  hover?: boolean;
}

/**
 * A small panel that opens from an item of the line, such as an app's
 * windows, the quick settings, or the calendar. One is open at a time.
 *
 * It grows out of the item that opened it, its rows follow one after
 * another, and it closes on a click elsewhere in the island or when the
 * pointer has left the island for a moment.
 */
export class Dropdown {
  private readonly el: HTMLElement;
  private readonly line: HTMLElement;
  private readonly onChange: () => void;
  private current: string | null = null;
  private anchor: HTMLElement | null = null;
  private signature = "";
  private closing: Animation | null = null;
  private options: DropdownOptions = {};
  private leaveTimer: ReturnType<typeof setTimeout> | undefined;
  private touched = 0;
  private intent = 0;

  /** Whether a press that began in the dropdown is still held. */
  private pressed = false;
  /** Whether the pointer is outside the island. */
  private away = false;

  /**
   * @param el the dropdown element.
   * @param line the line it opens from.
   * @param onChange called when it opens, changes size or closes.
   */
  constructor(el: HTMLElement, line: HTMLElement, onChange: () => void) {
    this.el = el;
    this.line = line;
    this.onChange = onChange;

    document.addEventListener("pointerdown", (event) => {
      const target = event.target;
      if (!(target instanceof Node)) {
        return;
      }
      if (el.contains(target)) {
        this.touched = performance.now();
        this.pressed = true;
      } else if (this.anchor === null || !this.anchor.contains(target)) {
        this.close();
      }
    });
    for (const type of ["pointerup", "pointercancel"]) {
      document.addEventListener(type, () => {
        this.pressed = false;
      });
    }
    document.addEventListener("pointerout", (event) => {
      if (event.relatedTarget === null) {
        // A finger lifted off what it tapped has not gone elsewhere.
        this.away = event.pointerType !== "touch";
        this.closeAfterLeaving();
      }
    });
    document.addEventListener("pointerover", (event) => {
      this.away = false;
      clearTimeout(this.leaveTimer);
      const target = event.target;
      if (this.current !== null && this.options.hover === true && target instanceof Node) {
        const inside = el.contains(target) || (this.anchor?.contains(target) ?? false);
        if (!inside) {
          this.closeLater(HOVER_LEAVE_DELAY);
        }
      }
    });
    new ResizeObserver(() => onChange()).observe(el);
  }

  /** A deferred menu is valid only until the next request, open or dismissal. */
  deferOpen(): () => boolean {
    const request = ++this.intent;
    return () => request === this.intent;
  }

  /** What is open, as the key it was opened with, or `null`. */
  get key(): string | null {
    return this.current;
  }

  /** The dropdown element, while it is open. */
  get element(): HTMLElement | null {
    return this.current === null ? null : this.el;
  }

  /** Whether what is open opened on hover, and closes by itself. */
  get onHover(): boolean {
    return this.current !== null && this.options.hover === true;
  }

  /** Milliseconds since the dropdown was last clicked, or opened. */
  sinceTouched(): number {
    return performance.now() - this.touched;
  }

  /**
   * Opens from `anchor`, filled by `fill`, replacing whatever was open.
   * `signature` describes the content, so {@link refresh} can skip
   * rebuilding it when nothing changed.
   */
  open(
    key: string,
    anchor: HTMLElement,
    signature: string,
    fill: (el: HTMLElement) => void,
    options: DropdownOptions = {},
  ): void {
    clearTimeout(this.leaveTimer);
    this.intent++;
    // Opening counts as a touch: the click that opened it can make another
    // window come to the front a moment later, such as the launcher giving
    // the keyboard back.
    this.touched = performance.now();
    this.endOptions();
    this.options = options;
    this.closing?.cancel();
    this.closing = null;
    this.anchor?.classList.remove("open");
    this.current = key;
    this.anchor = anchor;
    this.signature = signature;
    anchor.classList.add("open");
    this.el.replaceChildren();
    fill(this.el);
    this.el.classList.add("on");
    this.place();

    const enter = atBottom() ? "translateY(6px)" : "translateY(-6px)";
    animate(this.el, [
      { opacity: 0, transform: `${enter} scale(0.93)`, filter: "blur(4px)" },
      { opacity: 1, transform: "none", filter: "blur(0)" },
    ]);
    [...this.el.children].forEach((child, i) => {
      animate(
        child,
        [
          { opacity: 0, transform: enter },
          { opacity: 1, transform: "none" },
        ],
        { delay: 50 + i * 35, fill: "backwards" },
      );
    });
    // An app's menu waits for its recent files, and the pointer can leave
    // in the meantime.
    if (this.away) {
      this.closeAfterLeaving();
    }
    this.onChange();
  }

  /** Rebuilds the open dropdown in place, without animating, if `signature` changed. */
  refresh(signature: string, fill: (el: HTMLElement) => void): void {
    if (this.current === null || signature === this.signature) {
      return;
    }
    this.signature = signature;
    this.el.replaceChildren();
    fill(this.el);
    this.place();
    this.onChange();
  }

  /** Opens `key`, or closes it if it is the one open. */
  toggle(
    key: string,
    anchor: HTMLElement,
    signature: string,
    fill: (el: HTMLElement) => void,
    options: DropdownOptions = {},
  ): void {
    if (this.current === key) {
      this.close();
    } else {
      this.open(key, anchor, signature, fill, options);
    }
  }

  close(): void {
    this.intent++;
    clearTimeout(this.leaveTimer);
    if (this.current === null) {
      return;
    }
    this.current = null;
    this.signature = "";
    this.anchor?.classList.remove("open");
    this.anchor = null;
    this.endOptions();
    const fade = animate(
      this.el,
      [
        { opacity: 1, transform: "none" },
        { opacity: 0, transform: `translateY(${atBottom() ? 4 : -4}px) scale(0.97)` },
      ],
      { ...OUT, duration: 150, fill: "forwards" },
    );
    const done = (): void => {
      this.el.classList.remove("on");
      this.el.replaceChildren();
      this.onChange();
    };
    if (fade === null) {
      done();
      return;
    }
    this.closing = fade;
    fade.onfinish = () => {
      fade.cancel();
      this.closing = null;
      done();
    };
  }

  /**
   * Keeps an open dropdown aligned with its item while the line moves, such as
   * when the line shrinks back after growing, so it never hangs where the
   * item used to be.
   */
  follow(): void {
    const anchor = this.anchor;
    // An item on its way out of the line has no place to follow.
    if (this.current !== null && anchor?.isConnected === true && anchor.offsetWidth > 0) {
      this.place();
    }
  }

  /** Closes after a moment, for when the pointer is outside the island. */
  private closeAfterLeaving(): void {
    if (this.current !== null && this.options.stayOnLeave !== true) {
      this.closeLater(this.options.hover === true ? HOVER_LEAVE_DELAY : LEAVE_DELAY);
    }
  }

  private closeLater(delay: number): void {
    clearTimeout(this.leaveTimer);
    this.leaveTimer = setTimeout(() => {
      // A slider dragged past the edge is still in use.
      if (this.pressed) {
        this.closeLater(delay);
      } else {
        this.close();
      }
    }, delay);
  }

  /** Tells whoever opened the dropdown that it is closing, once. */
  private endOptions(): void {
    const onClose = this.options.onClose;
    this.options = {};
    onClose?.();
  }

  /**
   * Centres the dropdown on its anchor, inside the window. The line may
   * still be tucked away or on its way back, as when the shortcut opens the
   * launcher, so what counts is where the line comes to rest.
   */
  private place(): void {
    const anchor = this.anchor;
    if (anchor === null) {
      return;
    }
    const rect = anchor.getBoundingClientRect();
    const line = layoutRect(this.line);
    const width = this.el.offsetWidth;
    const centre = rect.left + rect.width / 2;
    const left = Math.min(Math.max(centre - width / 2, EDGE), innerWidth - width - EDGE);
    this.el.style.left = `${Math.round(left)}px`;
    const bottom = atBottom();
    const depth = bottom ? innerHeight - line.y : line.y + line.height;
    const inset = `${Math.round(depth + GAP)}px`;
    this.el.style.top = bottom ? "auto" : inset;
    this.el.style.bottom = bottom ? inset : "auto";
    const origin = bottom ? "calc(100% + 12px)" : "-12px";
    this.el.style.transformOrigin = `${Math.round(centre - left)}px ${origin}`;
  }
}
