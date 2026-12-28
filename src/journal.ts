export type DaySummary = { day: string; count: number; minutes: number; note: boolean };
export type Month = { today: string; days: DaySummary[] };
export type DayPage = { today: string; day: string; minutes: number; blocks: { started: number; minutes: number }[]; note: string };
export type Stats = { week: DaySummary[]; streak: number };

// Days are "2026-12-28". Noon keeps them away from clock changes.
const date = (day: string) => new Date(`${day}T12:00:00`);
const pad = (n: number) => String(n).padStart(2, "0");
export const dayOf = (d: Date) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;

export const localToday = () => dayOf(new Date());
export const format = (day: string, options: Intl.DateTimeFormatOptions) => date(day).toLocaleDateString("en-US", options);
export const longDay = (day: string) => format(day, { weekday: "long", month: "long", day: "numeric" });

export function addDays(day: string, n: number) {
  const d = date(day);
  d.setDate(d.getDate() + n);
  return dayOf(d);
}
export function addMonths(month: string, n: number) {
  const [y, m] = month.split("-").map(Number);
  return dayOf(new Date(y, m - 1 + n, 1, 12)).slice(0, 7);
}

/** 1 is Monday and 7 is Sunday, as this PC's region prefers. */
export function firstWeekday(): number {
  const locale = new Intl.Locale(navigator.language) as Intl.Locale & { getWeekInfo?: () => { firstDay: number } };
  return locale.getWeekInfo?.().firstDay ?? 1;
}
/** The days of a month in order, with `null` for the gaps before the first one. */
export function monthGrid(month: string, first: number): (string | null)[] {
  const [y, m] = month.split("-").map(Number);
  const gaps = (new Date(y, m - 1, 1, 12).getDay() - (first % 7) + 7) % 7;
  const count = new Date(y, m, 0, 12).getDate();
  return [...Array<null>(gaps).fill(null), ...Array.from({ length: count }, (_, i) => `${month}-${pad(i + 1)}`)];
}

export function duration(minutes: number) {
  const h = Math.floor(minutes / 60), m = minutes % 60;
  return h && m ? `${h} h ${m} min` : h ? `${h} h` : `${m} min`;
}
export const pomodoros = (n: number) => `${n} ${n === 1 ? "pomodoro" : "pomodoros"}`;
