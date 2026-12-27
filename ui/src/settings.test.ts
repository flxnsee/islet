import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  DEFAULT_SETTINGS,
  type Settings,
  type SettingsChange,
  SettingsModel,
  applyChange,
  followsSeasons,
} from "./settings";

describe("applyChange", () => {
  it("changes only what it is about", () => {
    const changed = applyChange(DEFAULT_SETTINGS, { type: "show", item: "media", on: false });
    expect(changed).toEqual({
      ...DEFAULT_SETTINGS,
      show: { ...DEFAULT_SETTINGS.show, media: false },
    });
    expect(DEFAULT_SETTINGS.show.media).toBe(true);
  });

  it("makes every kind of change", () => {
    const changes: SettingsChange[] = [
      { type: "takeOver", on: false },
      { type: "hideCompletely", on: true },
      { type: "theme", id: "winter", auto: false },
      { type: "spot", edge: "bottom", place: "right" },
      { type: "dock", on: true },
      { type: "slideAway", on: false },
      { type: "hideInFullscreen", on: false },
      { type: "shortcut", on: false },
      { type: "checkUpdates", on: false },
      { type: "lyrics", on: true },
      { type: "colorMode", mode: "dark" },
      { type: "accent", accent: "#3f7fd6" },
      { type: "background", background: "#20242c" },
      { type: "seeThrough", amount: "more" },
      { type: "size", size: "large" },
      { type: "corners", corners: "square" },
      { type: "particles", on: false },
      { type: "clockHours", hours: "twentyFour" },
      { type: "clockDate", on: true },
      { type: "popupStay", stay: "long" },
      { type: "focus", part: "work", minutes: 50 },
    ];
    const changed = changes.reduce(applyChange, DEFAULT_SETTINGS);
    expect(changed).toEqual({
      taskbar: { takeOver: false, hideCompletely: true },
      theme: { id: "winter", auto: false },
      look: {
        mode: "dark",
        accent: "#3f7fd6",
        background: "#20242c",
        seeThrough: "more",
        size: "large",
        corners: "square",
        particles: false,
      },
      island: { edge: "bottom", place: "right", dock: true, slideAway: false, hideInFullscreen: false },
      show: DEFAULT_SETTINGS.show,
      clock: { hours: "twentyFour", date: true },
      popups: { stay: "long" },
      focus: { work: 50, shortBreak: 5, longBreak: 15 },
      launcher: { shortcut: false },
      updates: { check: false },
      lyrics: { find: true },
    });
    expect(applyChange(changed, { type: "resetLook" })).toEqual({
      ...changed,
      look: DEFAULT_SETTINGS.look,
      theme: DEFAULT_SETTINGS.theme,
    });
    expect(applyChange(changed, { type: "reset" })).toEqual(DEFAULT_SETTINGS);
  });
});

describe("followsSeasons", () => {
  it("needs the seasons on and no theme chosen", () => {
    expect(followsSeasons({ id: null, auto: true })).toBe(true);
    expect(followsSeasons({ id: null, auto: false })).toBe(false);
    expect(followsSeasons({ id: "winter", auto: true })).toBe(false);
  });
});

describe("SettingsModel", () => {
  const off: Settings = applyChange(DEFAULT_SETTINGS, { type: "takeOver", on: false });
  let shown: Settings[];
  let done: { resolve: () => void; reject: (err: Error) => void }[];
  let model: SettingsModel;

  beforeEach(() => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    shown = [];
    done = [];
    model = new SettingsModel(
      () => new Promise<void>((resolve, reject) => done.push({ resolve, reject })),
      (settings) => shown.push(settings),
    );
    model.receive({ revision: 0, settings: DEFAULT_SETTINGS });
    shown = [];
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("shows a change before it is saved", async () => {
    const change = model.change({ type: "takeOver", on: false });
    expect(shown).toEqual([off]);
    model.receive({ revision: 1, settings: off });
    done[0]?.resolve();
    await change;
    expect(model.current).toEqual(off);
  });

  it("waits for the last change before it listens again", async () => {
    const first = model.change({ type: "takeOver", on: false });
    const second = model.change({ type: "takeOver", on: true });
    expect(done).toHaveLength(1);
    model.receive({ revision: 1, settings: off });
    expect(model.current).toEqual(DEFAULT_SETTINGS);
    done[0]?.resolve();
    await first;
    expect(done).toHaveLength(2);
    expect(model.current).toEqual(DEFAULT_SETTINGS);
    model.receive({ revision: 2, settings: DEFAULT_SETTINGS });
    done[1]?.resolve();
    await second;
    expect(model.current).toEqual(DEFAULT_SETTINGS);
  });

  it("continues the queue when an earlier save fails", async () => {
    const first = model.change({ type: "spot", edge: "top", place: "left" });
    const last = model.change({ type: "spot", edge: "top", place: "right" });
    expect(done).toHaveLength(1);
    done[0].reject(new Error("busy"));
    await first;
    expect(model.current.island.place).toBe("right");
    expect(done).toHaveLength(2);
    model.receive({ revision: 1, settings: model.current });
    done[1].resolve();
    await last;
    expect(model.current.island.place).toBe("right");
  });

  it("goes back when a change fails", async () => {
    const change = model.change({ type: "takeOver", on: false });
    done[0]?.reject(new Error("no room"));
    await change;
    expect(model.current).toEqual(DEFAULT_SETTINGS);
  });

  it("ignores older settings", () => {
    model.receive({ revision: 2, settings: off });
    model.receive({ revision: 1, settings: DEFAULT_SETTINGS });
    expect(model.current).toEqual(off);
  });

  it("keeps changes without Rust to save them", async () => {
    const alone = new SettingsModel(
      () => Promise.resolve(),
      () => {},
    );
    await alone.change({ type: "takeOver", on: false });
    expect(alone.current).toEqual(off);
  });
});
