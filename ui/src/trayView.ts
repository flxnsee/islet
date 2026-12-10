import { icon } from "./icons";
import { roll } from "./motion";
import type { InputLanguage, ShellPanel } from "./status";

/**
 * The two small buttons before the clock, as at the taskbar's end: a
 * chevron that opens the tray's hidden icons, and the input language,
 * such as "ENG", that moves to the next language. Like the taskbar, the
 * language is left out while only one keyboard layout is installed.
 */
export class TrayView {
  private readonly lang: HTMLElement;
  private readonly code: HTMLElement;

  /**
   * @param tray the chevron button.
   * @param lang the language button.
   * @param onPanel opens a Windows panel.
   */
  constructor(tray: HTMLElement, lang: HTMLElement, onPanel: (panel: ShellPanel) => void) {
    tray.innerHTML = icon("chevronUp");
    tray.dataset.tip = "Show hidden icons";
    tray.setAttribute("aria-label", "Show hidden icons");
    tray.addEventListener("click", () => onPanel("hiddenIcons"));

    this.lang = lang;
    this.code = document.createElement("b");
    this.code.className = "roll";
    lang.append(this.code);
    lang.hidden = true;
    lang.addEventListener("click", () => onPanel("inputSwitcher"));
  }

  /** Shows the input language of the window in front. */
  setLanguage(language: InputLanguage | null): void {
    this.lang.hidden = language === null;
    if (language === null) {
      return;
    }
    roll(this.code, language.code);
    this.lang.dataset.tip = language.name;
    this.lang.setAttribute("aria-label", `${language.name}. Switch input language`);
  }
}
