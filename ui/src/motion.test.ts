import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Keyed } from "./motion";

/** As much of an element as a keyed row uses. */
class FakeElement {
  readonly dataset: Record<string, string> = {};
  children: FakeElement[] = [];
  private parent: FakeElement | null = null;
  private readonly classes = new Set<string>();
  readonly classList = {
    add: (name: string): void => void this.classes.add(name),
    contains: (name: string): boolean => this.classes.has(name),
  };

  get firstElementChild(): FakeElement | null {
    return this.children[0] ?? null;
  }

  get nextElementSibling(): FakeElement | null {
    const row = this.parent?.children ?? [];
    return row[row.indexOf(this) + 1] ?? null;
  }

  insertBefore(node: FakeElement, ref: FakeElement | null): void {
    node.remove();
    this.children.splice(ref === null ? this.children.length : this.children.indexOf(ref), 0, node);
    node.parent = this;
  }

  remove(): void {
    const row = this.parent?.children;
    row?.splice(row.indexOf(this), 1);
    this.parent = null;
  }

  querySelectorAll(): FakeElement[] {
    return [];
  }

  getBoundingClientRect(): { width: number } {
    return { width: 34 };
  }

  /** Never ends, so what leaves stays to be looked at. */
  animate(): { finished: Promise<void> } {
    return { finished: new Promise(() => {}) };
  }
}

beforeEach(() => {
  vi.stubGlobal("HTMLElement", FakeElement);
  vi.stubGlobal("matchMedia", () => ({ matches: false }));
  vi.stubGlobal("CSS", { supports: () => false });
  vi.stubGlobal("requestAnimationFrame", () => 0);
});

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("reconcile", () => {
  const items = (keys: string): Keyed[] =>
    [...keys].map((key) => ({ key, make: () => new FakeElement() as unknown as HTMLElement }));

  /** The keys in the row after showing each of `steps`, leaving ones in lower case. */
  const show = async (...steps: string[]): Promise<string> => {
    const { reconcile } = await import("./motion");
    const row = new FakeElement();
    const still = new FakeElement();
    still.dataset.static = "";
    row.insertBefore(still, null);
    for (const keys of steps) {
      reconcile(row as unknown as HTMLElement, items(keys));
    }
    return row.children
      .filter((child) => child !== still)
      .map((child) => {
        const key = child.dataset.key ?? "";
        return child.classList.contains("leaving") ? key.toLowerCase() : key;
      })
      .join("");
  };

  it("lets an item leave from where it is", async () => {
    expect(await show("ABC", "BC")).toBe("aBC");
    expect(await show("ABC", "AC")).toBe("AbC");
    expect(await show("ABCD", "AD")).toBe("AbcD");
    // Shown again while the item is still on its way out.
    expect(await show("ABC", "AC", "AC")).toBe("AbC");
  });

  it("adds and moves items around the ones that stay", async () => {
    expect(await show("", "ABC")).toBe("ABC");
    expect(await show("AC", "ABC")).toBe("ABC");
    expect(await show("ABC", "CAB")).toBe("CAB");
    expect(await show("ABC", "ADC")).toBe("AbDC");
  });
});
