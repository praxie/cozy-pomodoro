/** One file with everything, to keep somewhere else or to move to another phone. */
import type { Note } from "./history";
import type { Ended } from "./timer";

export type Profile = { id: number; name: string; focus: number; short: number; long: number; every: number };
export type Copy = { app: "cozy-pomodoro"; format: 1; notes: Note[]; sessions: Ended[]; profiles: Profile[]; active: number };

const within = (n: unknown, min: number, max: number) => Math.min(max, Math.max(min, Math.round(Number(n)) || min));

export const cleaned = (p: Profile): Profile => ({
  id: p.id, name: [...String(p.name).trim()].slice(0, 20).join("") || "Untitled",
  focus: within(p.focus, 1, 180), short: within(p.short, 1, 60), long: within(p.long, 1, 120), every: within(p.every, 2, 8),
});

/** Throws "newer" or "other" when the file cannot be used. */
export function read(text: string): Copy {
  let c: Copy;
  try { c = JSON.parse(text); } catch { throw "other"; }
  if (c?.app !== "cozy-pomodoro") throw "other";
  if (c.format !== 1) throw "newer";
  const day = /^\d{4}-\d\d-\d\d$/;
  const good = [c.notes, c.sessions, c.profiles].every(Array.isArray) && c.profiles.length > 0
    && c.notes.every((n) => day.test(n?.day) && typeof n.text === "string" && Number.isFinite(n.modified))
    && c.sessions.every((s) => ["focus", "short", "long"].includes(s?.mode) && typeof s.completed === "boolean"
      && [s.started, s.ended, s.planned_secs].every(Number.isFinite))
    && c.profiles.every((p) => Number.isFinite(p?.id));
  if (!good) throw "other";
  return { ...c, profiles: c.profiles.map(cleaned) };
}
