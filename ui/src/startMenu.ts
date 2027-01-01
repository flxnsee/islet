import { button, element, listRow } from "./dom";
import type { Dropdown } from "./dropdown";
import { type IconName, icon } from "./icons";
import { type PowerAction, type SystemCalls, type SystemTool, logFailure } from "./system";

/** The dropdown key of the Start button's menu. */
const START_MENU = "start-menu";

/** How long a button that asks "Sure?" waits for the second click. */
const SURE_DURATION = 3000;

/** A second click sooner than this is a double click, not an answer. */
const SURE_PAUSE = 400;

const TOOLS: { tool: SystemTool; label: string; glyph: IconName }[] = [
  { tool: "showDesktop", label: "Show desktop", glyph: "display" },
  { tool: "taskView", label: "Task view", glyph: "views" },
  { tool: "fileExplorer", label: "File Explorer", glyph: "folder" },
  { tool: "taskManager", label: "Task Manager", glyph: "pulse" },
  { tool: "settings", label: "Windows settings", glyph: "gear" },
];

const POWER: { action: PowerAction; label: string; glyph: IconName; sure: boolean }[] = [
  { action: "lock", label: "Lock", glyph: "lock", sure: false },
  { action: "sleep", label: "Sleep", glyph: "moon", sure: false },
  { action: "restart", label: "Restart", glyph: "restart", sure: true },
  { action: "shutDown", label: "Shut down", glyph: "power", sure: true },
];

/**
 * The menu of the Start button: the desktop and Windows' own tools, and
 * the power buttons. Restarting and shutting down close everything that
 * is open, so they take a second click.
 */
export class StartMenu {
  private readonly anchor: HTMLElement;
  private readonly dropdown: Dropdown;
  private readonly calls: SystemCalls;

  /** @param anchor the Start button, whose right click opens the menu. */
  constructor(anchor: HTMLElement, dropdown: Dropdown, calls: SystemCalls) {
    this.anchor = anchor;
    this.dropdown = dropdown;
    this.calls = calls;
    anchor.addEventListener("contextmenu", (event) => {
      event.preventDefault();
      if (dropdown.key === START_MENU) {
        dropdown.close();
      } else {
        this.open();
      }
    });
  }

  open(): void {
    this.dropdown.open(START_MENU, this.anchor, START_MENU, (el) => this.fill(el));
  }

  private fill(el: HTMLElement): void {
    for (const { tool, label, glyph } of TOOLS) {
      listRow(el, icon(glyph), label, () => {
        this.dropdown.close();
        this.calls.openTool(tool).catch(logFailure("open_tool"));
      });
    }
    element("div", "rule", el);
    const power = element("div", "power", el);
    for (const { action, label, glyph, sure } of POWER) {
      const entry = button("", power);
      entry.setAttribute("role", "menuitem");
      entry.dataset.tint = "rose";
      entry.innerHTML = icon(glyph);
      const text = element("span", "", entry);
      text.textContent = label;
      let timer: ReturnType<typeof setTimeout> | undefined;
      let askedAt = 0;
      entry.addEventListener("click", () => {
        if (sure && !entry.classList.contains("is-sure")) {
          entry.classList.add("is-sure");
          text.textContent = "Sure?";
          askedAt = performance.now();
          timer = setTimeout(() => {
            entry.classList.remove("is-sure");
            text.textContent = label;
          }, SURE_DURATION);
          return;
        }
        if (sure && performance.now() - askedAt < SURE_PAUSE) {
          return;
        }
        clearTimeout(timer);
        this.dropdown.close();
        this.calls.power(action).catch(logFailure("power"));
      });
    }
  }
}
