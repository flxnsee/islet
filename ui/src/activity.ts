/**
 * Which live activity or page the pill shows.
 *
 * The collapsed pill shows one activity: a running or paused timer comes
 * first, since it is what the user set up last, then media. The expanded
 * pill has a page per activity, plus the running apps and the timer
 * launcher, which are always there. It opens on the collapsed activity,
 * or on the running apps when there is none, as a taskbar would.
 */

export type Activity = "apps" | "media" | "timer";

/** Which live activities have something to show. */
export interface Activities {
  media: boolean;
  timer: boolean;
}

/** The activity the collapsed pill shows, or `null` for an empty pill. */
export function compactActivity(active: Activities): Activity | null {
  if (active.timer) {
    return "timer";
  }
  return active.media ? "media" : null;
}

/** The pages of the expanded pill, in order. */
export function expandedPages(active: Activities): Activity[] {
  return active.media ? ["apps", "media", "timer"] : ["apps", "timer"];
}

/** The page the pill opens on: the collapsed activity, or the running apps. */
export function defaultPage(active: Activities): Activity {
  return compactActivity(active) ?? "apps";
}

/**
 * The page `step` pages away from `page`, stopping at the first and last.
 * A page that no longer exists counts as the default one.
 */
export function movePage(active: Activities, page: Activity, step: number): Activity {
  const pages = expandedPages(active);
  const index = pages.indexOf(page);
  const from = index === -1 ? pages.indexOf(defaultPage(active)) : index;
  const to = Math.min(Math.max(from + Math.sign(step), 0), pages.length - 1);
  return pages[to] ?? defaultPage(active);
}

/** Keeps `page` if it still exists, or falls back to the default page. */
export function keepPage(active: Activities, page: Activity): Activity {
  return expandedPages(active).includes(page) ? page : defaultPage(active);
}

const PAGE_LABELS: Record<Activity, string> = {
  apps: "Apps",
  media: "Now playing",
  timer: "Timer",
};

/**
 * Small dots at the bottom of the expanded pill, one per page, shown only
 * when there is more than one. Clicking a dot opens its page.
 */
export class PageDots {
  private readonly root: HTMLElement;
  private readonly onSelect: (page: Activity) => void;
  private pages: Activity[] = [];

  constructor(pill: HTMLElement, onSelect: (page: Activity) => void) {
    this.root = document.createElement("div");
    this.root.className = "pages";
    this.root.setAttribute("role", "tablist");
    this.onSelect = onSelect;
    pill.append(this.root);
  }

  render(pages: Activity[], current: Activity): void {
    if (pages.join() !== this.pages.join()) {
      this.pages = pages;
      this.root.replaceChildren(...pages.map((page) => this.dot(page)));
    }
    this.root.hidden = pages.length < 2;
    for (const dot of this.root.children) {
      const selected = (dot as HTMLElement).dataset.page === current;
      dot.setAttribute("aria-selected", String(selected));
    }
  }

  private dot(page: Activity): HTMLButtonElement {
    const dot = document.createElement("button");
    dot.type = "button";
    dot.className = "page-dot";
    dot.dataset.page = page;
    dot.setAttribute("role", "tab");
    dot.setAttribute("aria-label", PAGE_LABELS[page]);
    dot.addEventListener("click", (event) => {
      // The pill itself toggles on click; choosing a page must not.
      event.stopPropagation();
      this.onSelect(page);
    });
    return dot;
  }
}
