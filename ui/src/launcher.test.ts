import { describe, expect, it } from "vitest";
import {
  type InstalledApp,
  MAX_LAUNCHER_PINS,
  Match,
  applyPins,
  appsByIds,
  fold,
  launcherKey,
  matchName,
  moveSelection,
  nameWords,
  searchApps,
} from "./launcher";

function apps(...names: string[]): InstalledApp[] {
  return names.map((name) => ({ id: `aumid:${name.toLowerCase()}`, name }));
}

function names(list: InstalledApp[]): string[] {
  return list.map((app) => app.name);
}

describe("fold", () => {
  it("drops case and accents", () => {
    expect(fold("Café Ünïcode")).toBe("cafe unicode");
  });

  it("treats Arabic letters typed in place of each other as one", () => {
    expect(fold("مكتبة")).toBe(fold("مكتبه"));
    expect(fold("المصلى")).toBe(fold("المصلي"));
    expect(fold("إعـدادات")).toBe(fold("اعدادات"));
    expect(matchName("مكتبة الصور", "مكتبه")).toBe(Match.Prefix);
  });
});

describe("nameWords", () => {
  it("splits at spaces, punctuation and inner capitals", () => {
    expect(nameWords("Windows PowerShell (x86)")).toEqual(["windows", "power", "shell", "x86"]);
    expect(nameWords("7-Zip File_Manager")).toEqual(["7", "zip", "file", "manager"]);
  });
});

describe("matchName", () => {
  it("ranks how well a name matches", () => {
    expect(matchName("Paint", "paint")).toBe(Match.Exact);
    expect(matchName("Paint 3D", "pai")).toBe(Match.Prefix);
    expect(matchName("Microsoft Edge", "edge")).toBe(Match.WordPrefix);
    expect(matchName("Windows PowerShell", "shell")).toBe(Match.WordPrefix);
    expect(matchName("Visual Studio Code", "code vis")).toBe(Match.WordPrefix);
    expect(matchName("Visual Studio Code", "vsc")).toBe(Match.Initials);
    expect(matchName("Notepad", "tepa")).toBe(Match.Contains);
    expect(matchName("Calculator", "clc")).toBe(Match.Scattered);
    expect(matchName("Windows Terminal", "trml")).toBe(Match.Scattered);
  });

  it("only matches scattered letters from the start of a word", () => {
    expect(matchName("Microsoft Edge", "code")).toBeNull();
  });

  it("ignores case, accents and extra spaces", () => {
    expect(matchName("Café", "  CAFE ")).toBe(Match.Exact);
    expect(matchName("Visual Studio Code", "visual   studio")).toBe(Match.Prefix);
  });

  it("does not match what is not there", () => {
    expect(matchName("Notepad", "xyz")).toBeNull();
    expect(matchName("Notepad", "")).toBeNull();
    expect(matchName("Notepad", "   ")).toBeNull();
    // A single letter only matches the way a person would expect.
    expect(matchName("Notepad", "d")).toBe(Match.Contains);
    expect(matchName("Calculator", "z")).toBeNull();
  });
});

describe("searchApps", () => {
  const installed = apps(
    "Calculator",
    "Camera",
    "Character Map",
    "Code",
    "Microsoft Edge",
    "Notepad",
    "Notepad++",
    "Visual Studio Code",
  );

  it("lists every app for an empty search", () => {
    expect(searchApps(installed, "")).toEqual(installed);
    expect(searchApps(installed, "  ")).toEqual(installed);
  });

  it("puts better matches first, then shorter names", () => {
    expect(names(searchApps(installed, "code"))).toEqual(["Code", "Visual Studio Code"]);
    expect(names(searchApps(installed, "note"))).toEqual(["Notepad", "Notepad++"]);
    expect(names(searchApps(installed, "ca"))).toEqual(["Camera", "Calculator", "Character Map"]);
    expect(names(searchApps(installed, "edge"))).toEqual(["Microsoft Edge"]);
  });

  it("keeps to the limit", () => {
    expect(searchApps(installed, "c", 2)).toHaveLength(2);
  });

  it("finds nothing when nothing matches", () => {
    expect(searchApps(installed, "qqq")).toEqual([]);
  });

  it("puts the more used first among equal matches", () => {
    const used = ["aumid:notepad++", "aumid:calculator"];
    expect(names(searchApps(installed, "note", undefined, used))).toEqual(["Notepad++", "Notepad"]);
    expect(names(searchApps(installed, "ca", undefined, used))).toEqual([
      "Calculator",
      "Camera",
      "Character Map",
    ]);
    // A better match still wins over use.
    expect(names(searchApps(installed, "code", undefined, ["aumid:visual studio code"]))).toEqual([
      "Code",
      "Visual Studio Code",
    ]);
  });
});

describe("appsByIds", () => {
  it("keeps the order of the ids and leaves out apps no longer installed", () => {
    const list = apps("Mail", "Maps", "Music");
    expect(names(appsByIds(list, ["aumid:music", "aumid:gone", "aumid:mail"]))).toEqual(["Music", "Mail"]);
  });
});

describe("applyPins", () => {
  it("pins, unpins and moves as Rust does", () => {
    let pins = applyPins([], { type: "pin", app: "a" });
    pins = applyPins(pins, { type: "pin", app: "b" });
    pins = applyPins(pins, { type: "pin", app: "c", index: 0 });
    expect(applyPins(pins, { type: "pin", app: "a" })).toEqual(["c", "a", "b"]);
    expect(applyPins(pins, { type: "movePin", app: "c", index: 9 })).toEqual(["a", "b", "c"]);
    expect(applyPins(pins, { type: "unpin", app: "a" })).toEqual(["c", "b"]);
    expect(applyPins(pins, { type: "launched", app: "z" })).toEqual(pins);
  });

  it("stops at the limit", () => {
    const full = Array.from({ length: MAX_LAUNCHER_PINS }, (_, i) => String(i));
    expect(applyPins(full, { type: "pin", app: "more" })).toEqual(full);
  });
});

describe("moveSelection", () => {
  it("wraps around the results", () => {
    expect(moveSelection(0, 1, 3)).toBe(1);
    expect(moveSelection(2, 1, 3)).toBe(0);
    expect(moveSelection(0, -1, 3)).toBe(2);
  });

  it("has nothing to select without results", () => {
    expect(moveSelection(0, 1, 0)).toBe(-1);
  });
});

describe("launcherKey", () => {
  it("moves, starts and closes", () => {
    const action = (key: string) => launcherKey({ key, isComposing: false });
    expect(action("ArrowDown")).toBe("next");
    expect(action("ArrowUp")).toBe("previous");
    expect(action("Enter")).toBe("launch");
    expect(action("Escape")).toBe("close");
    expect(action("a")).toBeNull();
  });

  it("leaves every key to an input method while it composes", () => {
    for (const key of ["ArrowDown", "ArrowUp", "Enter", "Escape"]) {
      expect(launcherKey({ key, isComposing: true })).toBeNull();
    }
  });
});
