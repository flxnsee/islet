/** Creates a `tag` with `className`, and adds it to `parent` if given. */
export function element<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  className: string,
  parent?: HTMLElement,
): HTMLElementTagNameMap[K] {
  const el = document.createElement(tag);
  el.className = className;
  parent?.append(el);
  return el;
}

/** Creates a button with `className`, and adds it to `parent` if given. */
export function button(className: string, parent?: HTMLElement): HTMLButtonElement {
  const el = element("button", className, parent);
  el.type = "button";
  return el;
}

/** Adds a row to a dropdown: `svg`, then `text`, then `end` in small print. */
export function listRow(
  parent: HTMLElement,
  svg: string,
  text: string,
  onClick: () => void,
  end = "",
): HTMLButtonElement {
  const row = button("li", parent);
  row.setAttribute("role", "menuitem");
  row.innerHTML = svg;
  const title = element("span", "t", row);
  title.textContent = text;
  if (end !== "") {
    element("span", "end", row).textContent = end;
  }
  row.addEventListener("click", onClick);
  return row;
}

/** What {@link setMarkup} last put where; browsers write markup back differently. */
const markups = new WeakMap<HTMLElement, string>();

/** Swaps the markup of `el`, only when it changed. */
export function setMarkup(el: HTMLElement, markup: string): void {
  if (markups.get(el) !== markup) {
    markups.set(el, markup);
    el.innerHTML = markup;
  }
}
