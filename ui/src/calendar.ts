/** A month, with January as 0. */
export interface Month {
  year: number;
  month: number;
}

/** A day in the calendar. */
export interface Day {
  day: number;
  /** Whether it belongs to the month shown, not the one before or after. */
  inside: boolean;
  today: boolean;
}

export function monthOf(date: Date): Month {
  return { year: date.getFullYear(), month: date.getMonth() };
}

/** The month `by` months after `month`. */
export function stepMonth(month: Month, by: number): Month {
  return monthOf(new Date(month.year, month.month + by, 1));
}

/** The whole weeks `month` touches, Monday first. */
export function monthDays(month: Month, today: Date): Day[] {
  const first = new Date(month.year, month.month, 1);
  // Days from Monday to the first of the month.
  const lead = (first.getDay() + 6) % 7;
  const length = new Date(month.year, month.month + 1, 0).getDate();
  const weeks = Math.ceil((lead + length) / 7);
  return Array.from({ length: weeks * 7 }, (_, i) => {
    const date = new Date(month.year, month.month, 1 - lead + i);
    return {
      day: date.getDate(),
      inside: date.getMonth() === month.month,
      today: date.toDateString() === today.toDateString(),
    };
  });
}

const weekdayFormat = new Intl.DateTimeFormat(undefined, { weekday: "short" });

/** Short names of the weekdays, Monday first. */
export function weekdayNames(): string[] {
  // 1 January 2024 was a Monday.
  return Array.from({ length: 7 }, (_, i) =>
    weekdayFormat.format(new Date(2024, 0, 1 + i)).slice(0, 2),
  );
}

const titleFormat = new Intl.DateTimeFormat(undefined, { month: "long", year: "numeric" });

/** The month's name and year. */
export function monthTitle(month: Month): string {
  return titleFormat.format(new Date(month.year, month.month, 1));
}
