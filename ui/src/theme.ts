import { invoke, isTauri } from "@tauri-apps/api/core";

/** What is happening on the island that a theme can react to. */
export type Activity = "mediaPlaying" | "timerRunning" | "charging";

export type ParticleKind = "snow" | "confetti" | "petals" | "leaves";

export interface ThemeParticles {
  type: ParticleKind;
  /** From 0 (none) to 1. */
  density: number;
}

/** A theme as Rust sends it from `theme_state`. */
export interface ThemePayload {
  id: string;
  name: string;
  /** The theme's stylesheet, its images and fonts put in as `data:` URLs. */
  styles: string;
  /** Each listed asset by its path in the pack, as a `data:` URL. */
  assets: Record<string, string>;
  particles: ThemeParticles | null;
  /** The reaction name each activity turns on. */
  reactions: Partial<Record<Activity, string>>;
}

/** The order reactions are listed in, so the attribute stays stable. */
const ACTIVITIES: readonly Activity[] = ["mediaPlaying", "timerRunning", "charging"];

/** Asks Rust for the chosen theme; `null` means the island's own look. */
export async function loadTheme(): Promise<ThemePayload | null> {
  if (!isTauri()) {
    return null;
  }
  return invoke<ThemePayload | null>("theme_state");
}

/** The reaction names to turn on while the `active` activities go on, each once. */
export function activeReactions(
  reactions: Partial<Record<Activity, string>>,
  active: ReadonlySet<Activity>,
): string[] {
  const names: string[] = [];
  for (const activity of ACTIVITIES) {
    const name = reactions[activity];
    if (name !== undefined && active.has(activity) && !names.includes(name)) {
      names.push(name);
    }
  }
  return names;
}

/**
 * Puts a theme on the page: its stylesheet goes over the island's own,
 * the root element names the theme in `data-theme`, and lists the
 * reactions that are on in `data-reactions`, so a theme can style
 * `[data-reactions~="lights-twinkle"] .line`.
 */
export class ThemeView {
  private theme: ThemePayload | null = null;
  private sheet: CSSStyleSheet | null = null;
  private readonly active = new Set<Activity>();

  constructor(private readonly root: HTMLElement = document.documentElement) {}

  /** The theme on the page, or `null` for the island's own look. */
  get current(): ThemePayload | null {
    return this.theme;
  }

  apply(theme: ThemePayload | null): void {
    const sheets = document.adoptedStyleSheets.filter((sheet) => sheet !== this.sheet);
    this.sheet = null;
    if (theme !== null && theme.styles !== "") {
      // A constructed sheet comes after the page's own in the cascade, so
      // the theme wins ties. `@import` rules are ignored in it.
      const sheet = new CSSStyleSheet();
      try {
        sheet.replaceSync(theme.styles);
        this.sheet = sheet;
        sheets.push(sheet);
      } catch (err: unknown) {
        console.error(`failed to apply the styles of the theme ${theme.id}`, err);
      }
    }
    document.adoptedStyleSheets = sheets;
    this.theme = theme;
    if (theme === null) {
      delete this.root.dataset.theme;
    } else {
      this.root.dataset.theme = theme.id;
    }
    this.updateReactions();
  }

  /** Records whether `activity` goes on now. */
  setActive(activity: Activity, on: boolean): void {
    if (on === this.active.has(activity)) {
      return;
    }
    if (on) {
      this.active.add(activity);
    } else {
      this.active.delete(activity);
    }
    this.updateReactions();
  }

  private updateReactions(): void {
    const names = this.theme === null ? [] : activeReactions(this.theme.reactions, this.active);
    if (names.length === 0) {
      delete this.root.dataset.reactions;
    } else {
      this.root.dataset.reactions = names.join(" ");
    }
  }
}
