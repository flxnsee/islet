import type { ClockHours } from "./settings";

/** How the clock writes the time and the day, in the user's language. */

/** Writes the time as `hours` asks, or as the user's language does. */
export function timeFormat(hours: ClockHours, locale?: string): Intl.DateTimeFormat {
  const cycle = { system: {}, twelve: { hour12: true }, twentyFour: { hourCycle: "h23" } } as const;
  return new Intl.DateTimeFormat(locale, { hour: "numeric", minute: "2-digit", ...cycle[hours] });
}

/** Writes the day short enough for the line, such as "Sat, Dec 20". */
export function shortDay(date: Date, locale?: string): string {
  return new Intl.DateTimeFormat(locale, {
    calendar: "gregory",
    weekday: "short",
    day: "numeric",
    month: "short",
  }).format(date);
}
