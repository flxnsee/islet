/**
 * Motion shared by the whole island: spring easings, things springing in
 * and out of a row, a slot that swaps its content while it springs to the
 * new width, rolling digits, and a frame loop that only runs while
 * something moves.
 *
 * Everything respects `prefers-reduced-motion`: changes then happen at once.
 */
import { POP, SOFT, type SpringEasing, springEasing } from "./spring";

const reduced = matchMedia("(prefers-reduced-motion: reduce)");

/** Whether the user asked for less motion. */
export function reducedMotion(): boolean {
  return reduced.matches;
}

const supportsLinear = CSS.supports("transition-timing-function", "linear(0, 1)");

function easing(config: typeof SOFT, fallback: SpringEasing): SpringEasing {
  return supportsLinear ? springEasing(config) : fallback;
}

/** The default motion: settles with a whisper of overshoot. */
export const SOFT_EASING = easing(SOFT, { easing: "cubic-bezier(0.25, 0.8, 0.25, 1)", duration: 450 });

/** Small things popping in, with a little bounce. */
export const POP_EASING = easing(POP, { easing: "cubic-bezier(0.34, 1.56, 0.64, 1)", duration: 420 });

/** Things on their way out: quick and without bounce. */
export const OUT: KeyframeAnimationOptions = { duration: 200, easing: "cubic-bezier(0.4, 0, 1, 1)" };

/** Options for a {@link POP_EASING} animation. */
export function pop(options: KeyframeAnimationOptions = {}): KeyframeAnimationOptions {
  return { duration: POP_EASING.duration, easing: POP_EASING.easing, ...options };
}

/**
 * Publishes the easings as CSS custom properties (`--soft`, `--soft-ms`,
 * `--pop`, `--pop-ms`), so CSS transitions use the same springs.
 */
export function installEasings(root: HTMLElement = document.documentElement): void {
  for (const [name, value] of [
    ["soft", SOFT_EASING],
    ["pop", POP_EASING],
  ] as const) {
    root.style.setProperty(`--${name}`, value.easing);
    root.style.setProperty(`--${name}-ms`, `${value.duration}ms`);
  }
}

/**
 * Runs a Web Animation with the soft spring unless `options` say otherwise.
 * Returns `null`, and does nothing, when motion is reduced.
 */
export function animate(
  el: Element | null | undefined,
  keyframes: Keyframe[],
  options: KeyframeAnimationOptions = {},
): Animation | null {
  if (el === null || el === undefined || reduced.matches) {
    return null;
  }
  return el.animate(keyframes, {
    duration: SOFT_EASING.duration,
    easing: SOFT_EASING.easing,
    ...options,
  });
}

/* ---------- Frame loop ---------- */

const frameHandlers = new Set<() => void>();
let loopUntil = 0;
let looping = false;

/**
 * Calls `handler` on every frame while something moves, for things that
 * must follow moving elements, such as the notches in the line.
 */
export function onMotionFrame(handler: () => void): void {
  frameHandlers.add(handler);
}

/**
 * Keeps the frame handlers running for `ms`. Called whenever something
 * starts to move; an idle island runs no frames at all.
 */
export function kick(ms = 1000): void {
  loopUntil = Math.max(loopUntil, performance.now() + (reduced.matches ? 0 : ms));
  if (looping) {
    return;
  }
  looping = true;
  const frame = (now: number): void => {
    for (const handler of frameHandlers) {
      handler();
    }
    if (now < loopUntil) {
      requestAnimationFrame(frame);
    } else {
      looping = false;
    }
  };
  requestAnimationFrame(frame);
}

/* ---------- Keyed rows: items spring in and out, neighbours slide ---------- */

/** Where a new item grows from. */
const GROW_FROM: Keyframe = { transform: "scale(0.4)", filter: "blur(4px)" };

/**
 * Springs `node` in: it grows from no width, so its neighbours slide
 * aside, while it scales up and comes into focus.
 */
export function enter(node: HTMLElement, delay = 0, from: Keyframe = GROW_FROM): void {
  const width = node.getBoundingClientRect().width;
  animate(
    node,
    [
      { width: "0px", opacity: 0, ...from },
      { width: `${width}px`, opacity: 1, transform: "none", filter: "blur(0)" },
    ],
    { delay, fill: "backwards" },
  );
}

/**
 * Shrinks `node` away and removes it. It stops taking clicks at once and
 * loses its ids, so a replacement can take them.
 */
export function leave(node: HTMLElement, delay = 0): Promise<void> {
  node.classList.add("leaving");
  for (const el of node.querySelectorAll("[id]")) {
    el.removeAttribute("id");
  }
  const width = node.getBoundingClientRect().width;
  const anim = animate(
    node,
    [
      { width: `${width}px`, opacity: 1, transform: "none", filter: "blur(0)" },
      { width: "0px", opacity: 0, ...GROW_FROM },
    ],
    { duration: 360, easing: "cubic-bezier(0.4, 0, 0.2, 1)", delay, fill: "forwards" },
  );
  if (anim === null) {
    node.remove();
    return Promise.resolve();
  }
  return anim.finished.then(
    () => node.remove(),
    () => node.remove(),
  );
}

/** An item of a keyed row. */
export interface Keyed {
  /** Stays the same for the same item from one render to the next. */
  key: string;
  /** Builds the item's element the first time it shows. */
  make: () => HTMLElement;
  /** Brings an existing or new element up to date. */
  update?: (el: HTMLElement) => void;
}

/**
 * Makes the children of `box` match `items`: existing elements are kept
 * and moved, new ones spring in, `stagger` ms apart, and missing ones
 * shrink away where they are. Children marked `data-static` are left alone.
 */
export function reconcile(box: HTMLElement, items: readonly Keyed[], stagger = 0): void {
  const live = new Map<string, HTMLElement>();
  for (const child of box.children) {
    if (
      child instanceof HTMLElement &&
      child.dataset.key !== undefined &&
      !child.classList.contains("leaving")
    ) {
      live.set(child.dataset.key, child);
    }
  }
  const keys = new Set(items.map((item) => item.key));
  /** Whether `el` is none of the items, so they go around it. */
  const passed = (el: HTMLElement): boolean =>
    el.dataset.static !== undefined ||
    el.classList.contains("leaving") ||
    (el.dataset.key !== undefined && !keys.has(el.dataset.key));
  const entering: HTMLElement[] = [];
  let prev: Element | null = null;
  for (const item of items) {
    let node = live.get(item.key);
    if (node === undefined) {
      node = item.make();
      node.dataset.key = item.key;
      entering.push(node);
    } else {
      live.delete(item.key);
    }
    item.update?.(node);
    let ref: Element | null = prev === null ? box.firstElementChild : prev.nextElementSibling;
    while (ref instanceof HTMLElement && passed(ref)) {
      ref = ref.nextElementSibling;
    }
    if (node !== ref) {
      box.insertBefore(node, ref);
    }
    prev = node;
  }
  for (const node of live.values()) {
    void leave(node);
  }
  entering.forEach((node, i) => enter(node, stagger * i));
  if (entering.length > 0 || live.size > 0) {
    kick();
  }
}

/* ---------- Slots: content that swaps while the slot springs to size ---------- */

const slotWidths = new WeakMap<HTMLElement, Animation>();

/**
 * Shows `content` in `slot` under `key`, or empties it for `null`. When the
 * key changes, the old content fades, shrinks and blurs away while the
 * slot springs to the new width and the new content blooms in. With the
 * same key nothing happens: the caller updates its content in place.
 *
 * Returns whether the content was swapped.
 */
export function morph(slot: HTMLElement, key: string, content: HTMLElement | null): boolean {
  if ((slot.dataset.key ?? "") === key) {
    return false;
  }
  slot.dataset.key = key;
  const from = slot.getBoundingClientRect().width;
  slotWidths.get(slot)?.cancel();

  for (const old of slot.querySelectorAll<HTMLElement>(":scope > .seg:not(.gone)")) {
    old.classList.add("gone");
    const fade = animate(
      old,
      [
        { opacity: 1, transform: "none", filter: "blur(0)" },
        { opacity: 0, transform: "scale(0.86)", filter: "blur(4px)" },
      ],
      { ...OUT, fill: "forwards" },
    );
    if (fade === null) {
      old.remove();
    } else {
      fade.onfinish = () => old.remove();
    }
  }

  let seg: HTMLElement | null = null;
  if (content !== null) {
    seg = document.createElement("div");
    seg.className = "seg";
    seg.append(content);
    slot.append(seg);
  }
  if (reduced.matches) {
    return true;
  }

  const to = seg === null ? 0 : seg.getBoundingClientRect().width;
  const grow = animate(slot, [{ width: `${from}px` }, { width: `${to}px` }]);
  if (grow !== null) {
    slotWidths.set(slot, grow);
  }
  if (seg !== null) {
    const fresh = from < 1;
    animate(
      seg,
      [
        {
          opacity: 0,
          transform: fresh ? "scale(0.6)" : "scale(0.92)",
          filter: fresh ? "blur(6px)" : "blur(3px)",
        },
        { opacity: 1, transform: "none", filter: "blur(0)" },
      ],
      pop({ delay: fresh ? 70 : 110, fill: "backwards" }),
    );
  }
  kick();
  return true;
}

/* ---------- Small touches ---------- */

/**
 * Sets the text of a `.roll` element so that each changed character slides
 * up and out while the new one slides in.
 */
export function roll(el: HTMLElement, text: string): void {
  const old = el.dataset.text;
  if (old === text) {
    return;
  }
  el.dataset.text = text;
  if (old === undefined || old.length !== text.length || reduced.matches) {
    el.replaceChildren(
      ...[...text].map((ch) => {
        const slot = document.createElement("span");
        slot.className = "rl";
        const glyph = document.createElement("span");
        glyph.textContent = ch;
        slot.append(glyph);
        return slot;
      }),
    );
    return;
  }
  [...text].forEach((ch, i) => {
    if (ch === old[i]) {
      return;
    }
    const slot = el.children[i];
    const prev = slot?.lastElementChild;
    if (slot === undefined || prev === null || prev === undefined) {
      return;
    }
    const next = document.createElement("span");
    next.textContent = ch;
    slot.append(next);
    const out = animate(
      prev,
      [
        { transform: "none", opacity: 1, filter: "blur(0)" },
        { transform: "translateY(-75%)", opacity: 0, filter: "blur(1.5px)" },
      ],
      { fill: "forwards" },
    );
    if (out === null) {
      prev.remove();
    } else {
      out.onfinish = () => prev.remove();
    }
    animate(next, [
      { transform: "translateY(75%)", opacity: 0, filter: "blur(1.5px)" },
      { transform: "none", opacity: 1, filter: "blur(0)" },
    ]);
  });
}

/** Swaps a button's icon with a little twist. */
export function swapIcon(button: HTMLElement, svg: string, label: string): void {
  if (button.dataset.icon === svg) {
    return;
  }
  const first = button.dataset.icon === undefined;
  button.dataset.icon = svg;
  button.innerHTML = svg;
  button.setAttribute("aria-label", label);
  if (!first) {
    animate(
      button.firstElementChild,
      [
        { transform: "scale(0.3) rotate(-70deg)", opacity: 0 },
        { transform: "none", opacity: 1 },
      ],
      pop(),
    );
  }
}
