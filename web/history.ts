/** Notes and history, with the questions that src-tauri/src/journal.rs answers on Windows.
 *  All of it is small enough to keep in memory. IndexedDB holds the lasting copy. */
import { addDays, dayOf, type DayPage, type DaySummary, type Month, type Stats } from "../src/journal.ts";
import type { Ended } from "./timer.ts";

export type Note = { day: string; text: string; modified: number };
const NOTE_LIMIT = 2000;

export interface Disk {
  load(): Promise<{ notes: Note[]; sessions: Ended[] }>;
  putNote(note: Note): Promise<void>;
  dropNote(day: string): Promise<void>;
  putSessions(sessions: Ended[]): Promise<void>;
  replace(notes: Note[], sessions: Ended[]): Promise<void>;
}

export class History {
  notes = new Map<string, Note>();
  /** By the second they started, so saving one twice changes nothing. */
  sessions = new Map<number, Ended>();
  private disk: Disk;
  constructor(disk: Disk) { this.disk = disk; }

  private fill(notes: Note[], sessions: Ended[]) {
    this.notes = new Map(notes.map((n) => [n.day, n]));
    this.sessions = new Map(sessions.map((s) => [s.started, s]));
  }
  async open() {
    const { notes, sessions } = await this.disk.load();
    this.fill(notes, sessions);
  }
  async replace(notes: Note[], sessions: Ended[]) {
    await this.disk.replace(notes, sessions);
    this.fill(notes, sessions);
  }
  async add(ended: Ended[]) {
    await this.disk.putSessions(ended);
    for (const s of ended) this.sessions.set(s.started, s);
  }
  /** An empty note is removed. */
  async saveNote(day: string, text: string, now: number) {
    if (!text.trim()) {
      await this.disk.dropNote(day);
      this.notes.delete(day);
      return;
    }
    const note = { day, text: [...text].slice(0, NOTE_LIMIT).join(""), modified: now };
    await this.disk.putNote(note);
    this.notes.set(day, note);
  }

  /** Completed focus blocks by the day they started, oldest first. */
  private done() {
    const days = new Map<string, Ended[]>();
    for (const s of [...this.sessions.values()].sort((a, b) => a.started - b.started)) {
      if (s.mode !== "focus" || !s.completed) continue;
      const day = dayOf(new Date(s.started * 1000));
      days.set(day, [...(days.get(day) ?? []), s]);
    }
    return days;
  }
  private summary(day: string, blocks: Ended[] = []): DaySummary {
    const secs = blocks.reduce((sum, b) => sum + b.planned_secs, 0);
    return { day, count: blocks.length, minutes: Math.round(secs / 60), note: this.notes.has(day) };
  }

  month(month: string, today: string): Month {
    const done = this.done();
    const days = [...new Set([...done.keys(), ...this.notes.keys()])].filter((d) => d.startsWith(`${month}-`)).sort();
    return { today, days: days.map((d) => this.summary(d, done.get(d))) };
  }
  day(day: string, today: string): DayPage {
    const blocks = this.done().get(day) ?? [];
    return {
      today, day, minutes: this.summary(day, blocks).minutes, note: this.notes.get(day)?.text ?? "",
      blocks: blocks.map((b) => ({ started: b.started, minutes: Math.round(b.planned_secs / 60) })),
    };
  }
  stats(today: string): Stats {
    const done = this.done();
    const week = [-6, -5, -4, -3, -2, -1, 0].map((n) => addDays(today, n)).map((d) => this.summary(d, done.get(d)));
    // Today does not break the streak until it is over.
    let streak = 0;
    for (let d = done.has(today) ? today : addDays(today, -1); done.has(d); d = addDays(d, -1)) streak++;
    return { week, streak };
  }
}
