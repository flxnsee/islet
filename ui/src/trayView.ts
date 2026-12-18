import { button, element } from "./dom";
import type { Dropdown } from "./dropdown";
import { icon } from "./icons";
import { roll } from "./motion";
import type { InputLanguage } from "./status";
import { type InputChoice, type SystemCalls, type TrayClick, type TrayIcon, logFailure } from "./system";

/** Dropdown keys: the tray's icons, and the input languages. */
const TRAY = "tray";
const LANGUAGES = "languages";

/**
 * The two small buttons before the clock, as at the taskbar's end: a
 * chevron that opens the icons apps put in the tray, and the input
 * language, such as "ENG", that opens the list of languages. Like the
 * taskbar, the language is left out while only one keyboard layout is
 * installed.
 */
export class TrayView {
  private readonly tray: HTMLElement;
  private readonly lang: HTMLElement;
  private readonly code: HTMLElement;
  private readonly dropdown: Dropdown;
  private readonly calls: SystemCalls;
  private icons: TrayIcon[] = [];
  /** The open grid of icons, and its buttons by icon. */
  private grid: HTMLElement | null = null;
  private readonly buttons = new Map<number, HTMLButtonElement>();
  private language: InputLanguage | null = null;
  private choices: InputChoice[] = [];
  private langShown = true;
  private languageRequest = 0;

  /**
   * @param tray the chevron button.
   * @param lang the language button.
   */
  constructor(tray: HTMLElement, lang: HTMLElement, dropdown: Dropdown, calls: SystemCalls) {
    this.dropdown = dropdown;
    this.calls = calls;

    this.tray = tray;
    tray.innerHTML = icon("chevronUp");
    tray.dataset.tip = "Show hidden icons";
    tray.setAttribute("aria-label", "Show hidden icons");
    tray.addEventListener("click", () => this.toggleTray());

    this.lang = lang;
    this.code = element("b", "roll", lang);
    lang.hidden = true;
    lang.addEventListener("click", () => this.toggleLanguages());
  }

  /** Which of the two buttons show. */
  setShown(tray: boolean, lang: boolean): void {
    this.tray.hidden = !tray;
    if (!tray && this.dropdown.key === TRAY) {
      this.dropdown.close();
    }
    this.langShown = lang;
    this.setLanguage(this.language);
  }

  /** Shows the input language of the window in front. */
  setLanguage(language: InputLanguage | null): void {
    this.language = language;
    this.lang.hidden = language === null || !this.langShown;
    if (language === null || !this.langShown) {
      this.languageRequest++;
      if (this.dropdown.key === LANGUAGES) this.dropdown.close();
      return;
    }
    roll(this.code, language.code);
    this.lang.dataset.tip = language.name;
    this.lang.setAttribute("aria-label", `${language.name}. Switch input language`);
  }

  /* ---------- Hidden icons ---------- */

  /** Shows the icons apps put in the tray. */
  setIcons(icons: TrayIcon[]): void {
    this.icons = icons;
    if (this.dropdown.key === TRAY) {
      this.drawIcons();
    }
  }

  private toggleTray(): void {
    this.dropdown.toggle(TRAY, this.tray, TRAY, (el) => {
      this.grid = element("div", "tray-icons", el);
      this.drawIcons();
    }, {
      onClose: () => {
        this.grid = null;
        this.buttons.clear();
      },
    });
  }

  /**
   * Draws the icons into the open grid. Apps change theirs at any time,
   * so a button stays in place while its icon does: otherwise a change
   * between two clicks would break up a double click.
   */
  private drawIcons(): void {
    const grid = this.grid;
    if (grid === null) {
      return;
    }
    for (const [id, el] of this.buttons) {
      if (!this.icons.some((entry) => entry.id === id)) {
        el.remove();
        this.buttons.delete(id);
      }
    }
    for (const entry of this.icons) {
      let el = this.buttons.get(entry.id);
      if (el === undefined) {
        el = this.iconButton(entry.id);
        this.buttons.set(entry.id, el);
        grid.append(el);
      }
      const img = el.querySelector("img");
      if (img !== null && img.getAttribute("src") !== entry.image) {
        img.src = entry.image;
      }
      el.title = entry.tip;
      el.setAttribute("aria-label", entry.tip.replace(/\s+/g, " ") || "Tray icon");
    }
    grid.querySelector(".empty")?.remove();
    if (this.icons.length === 0) {
      element("div", "empty", grid).textContent = "No hidden icons";
    }
  }

  private iconButton(id: number): HTMLButtonElement {
    const el = button("tray-icon");
    const img = element("img", "", element("div", "app-art", el));
    img.alt = "";
    img.draggable = false;
    const send = (click: TrayClick): void => {
      this.calls.trayClick(id, click).catch(logFailure("tray_click"));
    };
    // The second click of a double click is a click too, with a count.
    el.addEventListener("click", (event) => send(event.detail === 2 ? "double" : "left"));
    el.addEventListener("contextmenu", (event) => {
      event.preventDefault();
      send("right");
    });
    el.addEventListener("auxclick", (event) => {
      if (event.button === 1) {
        send("middle");
      }
    });
    // A middle press would otherwise start the browser's autoscroll.
    el.addEventListener("mousedown", (event) => {
      if (event.button === 1) {
        event.preventDefault();
      }
    });
    return el;
  }

  /* ---------- Input languages ---------- */

  private toggleLanguages(): void {
    if (this.dropdown.key === LANGUAGES) {
      this.dropdown.close();
      return;
    }
    const current = this.dropdown.deferOpen();
    const request = ++this.languageRequest;
    this.calls
      .languages()
      .then((choices) => {
        if (!current() || request !== this.languageRequest || this.lang.hidden) return;
        this.choices = choices;
        this.dropdown.open(LANGUAGES, this.lang, JSON.stringify(choices), (el) =>
          this.fillLanguages(el),
        );
      })
      .catch(logFailure("input_languages"));
  }

  private fillLanguages(el: HTMLElement): void {
    for (const choice of this.choices) {
      const row = button("li", el);
      row.classList.toggle("is-on", choice.active);
      row.setAttribute("role", "menuitemradio");
      row.setAttribute("aria-checked", String(choice.active));
      element("span", "code", row).textContent = choice.code;
      element("span", "t", row).textContent = choice.name;
      row.addEventListener("click", () => {
        this.calls.setLanguage(choice.id).catch(logFailure("set_input_language"));
        this.dropdown.close();
      });
    }
  }
}
