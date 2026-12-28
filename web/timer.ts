/** The rules of src-tauri/src/timer.rs for a phone. The page stops when the phone locks, so
 *  everything is worked out from the clock: a block keeps going while nobody is looking. */
import type { Mode, Snapshot, Status } from "../src/timer.svelte";

/** Block lengths in milliseconds, and how many pomodoros earn a long break. */
export type Lengths = { focus: number; short: number; long: number; every: number };
/** A block that is over, for the history. Times are in seconds. */
export type Ended = { mode: Mode; started: number; ended: number; planned_secs: number; completed: boolean };
/** `left` counts while idle or paused, `end` while running or finished. Milliseconds. */
export type Saved = {
  mode: Mode; status: Status; planned: number; left: number; end: number;
  started: number | null; completed: number; day: string;
};

/** Nobody needs to know they have been away for nine hours. */
const MOST_OVERTIME = 99 * 60 + 59;

export class Timer {
  lengths: Lengths;
  s: Saved;
  ended: Ended[] = [];

  constructor(lengths: Lengths, day: string, saved?: Saved | null) {
    this.lengths = lengths;
    this.s = saved ? { ...saved }
      : { mode: "focus", status: "idle", planned: lengths.focus, left: lengths.focus, end: 0, started: null, completed: 0, day };
  }

  /** On a new day the flowers start again, but an unfinished block is kept. */
  newDay(day: string) {
    if (this.s.day === day) return;
    this.s.day = day;
    this.s.completed = 0;
    if (this.s.status === "idle" || this.s.status === "finished") this.load("focus");
  }

  setLengths(lengths: Lengths) {
    this.lengths = lengths;
    if (this.s.status === "idle") this.load(this.s.mode);
  }

  next(): Mode {
    const done = this.s.completed + (this.s.status === "finished" ? 0 : 1);
    return this.s.mode !== "focus" ? "focus" : done % this.lengths.every === 0 ? "long" : "short";
  }

  private load(mode: Mode) {
    const planned = this.lengths[mode];
    Object.assign(this.s, { mode, planned, left: planned, status: "idle", started: null });
  }

  private run(now: number) {
    this.s.end = now + this.s.left;
    this.s.status = "running";
    this.s.started ??= Math.floor(now / 1000);
  }

  private record(now: number, completed: boolean) {
    const { mode, started, planned } = this.s;
    if (started === null) return;
    this.ended.push({ mode, started, ended: Math.floor(now / 1000), planned_secs: Math.floor(planned / 1000), completed });
    this.s.started = null;
  }

  /** Marks the block as finished when its time is up. Returns true when that happens. */
  update(now: number): boolean {
    if (this.s.status !== "running" || now < this.s.end) return false;
    this.s.status = "finished";
    if (this.s.mode === "focus") this.s.completed++;
    this.record(this.s.end, true);
    return true;
  }

  toggle(now: number) {
    this.update(now);
    if (this.s.status === "running") {
      this.s.left = this.s.end - now;
      this.s.status = "paused";
      return;
    }
    if (this.s.status === "finished") this.load(this.next());
    this.run(now);
  }

  /** Moves to the next block without starting it. A skipped focus block does not count. */
  skip(now: number) {
    this.update(now);
    const next = this.s.mode === "focus" && this.s.status !== "finished" ? "short" : this.next();
    this.record(now, false);
    this.load(next);
  }

  reset(now: number) {
    this.update(now);
    this.record(now, false);
    this.load(this.s.mode);
  }

  snapshot(now: number): Snapshot {
    const { mode, status, left, end, completed } = this.s;
    const waiting = status === "idle" || status === "paused";
    return {
      mode, status, completed, every: this.lengths.every, next: this.next(),
      remaining: Math.ceil((waiting ? left : Math.max(0, end - now)) / 1000),
      overtime: status === "finished" ? Math.min(MOST_OVERTIME, Math.max(0, Math.floor((now - end) / 1000))) : 0,
    };
  }
}
