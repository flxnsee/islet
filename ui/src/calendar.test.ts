import { describe, expect, it } from "vitest";
import { monthDays, monthTitle, stepMonth, weekdayNames } from "./calendar";

const december = { year: 2026, month: 11 };

describe("monthDays", () => {
  it("fills whole weeks from Monday", () => {
    const days = monthDays(december, new Date(2026, 11, 11));
    expect(days).toHaveLength(35);
    // 1 December 2026 is a Tuesday.
    expect(days.slice(0, 2)).toEqual([
      { day: 30, inside: false, today: false },
      { day: 1, inside: true, today: false },
    ]);
    expect(days.at(-1)).toEqual({ day: 3, inside: false, today: false });
  });

  it("marks today", () => {
    const days = monthDays(december, new Date(2026, 11, 11, 23, 59));
    expect(days.filter((day) => day.today).map((day) => day.day)).toEqual([11]);
    const next = monthDays({ year: 2027, month: 1 }, new Date(2026, 11, 11));
    expect(next.some((day) => day.today)).toBe(false);
  });

  it("needs four to six weeks", () => {
    const weeks = (year: number, month: number): number =>
      monthDays({ year, month }, new Date(0)).length / 7;
    expect(weeks(2027, 1)).toBe(4); // Monday 1 to Sunday 28 February 2027
    expect(weeks(2026, 7)).toBe(6);
  });
});

describe("stepMonth", () => {
  it("crosses years", () => {
    expect(stepMonth(december, 1)).toEqual({ year: 2027, month: 0 });
    expect(stepMonth({ year: 2027, month: 0 }, -1)).toEqual(december);
  });
});

describe("weekdayNames", () => {
  it.each(["en-US", "vi-VN", "ar-EG", "fa-IR"])("distinguishes every day in %s", (locale) => {
    expect(new Set(weekdayNames(locale)).size).toBe(7);
  });
});

it("keeps the localized heading on the same calendar as the grid", () => {
  expect(monthTitle(december, "fa-IR")).toBe(
    new Intl.DateTimeFormat("fa-IR-u-ca-gregory", { month: "long", year: "numeric" })
      .format(new Date(2026, 11, 1)),
  );
});
