import assert from "node:assert/strict";
import test from "node:test";
import { read } from "../copy.ts";
import { History, type Disk } from "../history.ts";
import { Timer, type Ended } from "../timer.ts";

const LENGTHS = { focus: 25_000, short: 5_000, long: 15_000, every: 4 };
const T = 1_800_000_000_000;
const nothing: Disk = {
  load: async () => ({ notes: [], sessions: [] }), putNote: async () => {}, dropNote: async () => {}, putSessions: async () => {}, replace: async () => {},
};
const at = (day: string, time: string) => new Date(`${day}T${time}:00`).getTime() / 1000;
const focus = (started: number, completed = true): Ended => ({ mode: "focus", started, ended: started + 1500, planned_secs: 1500, completed });

test("a block goes on while the phone is locked", () => {
  const t = new Timer(LENGTHS, "d");
  t.toggle(T);
  assert.equal(t.snapshot(T + 10_000).remaining, 15);
  assert.equal(t.update(T + 65_000), true);
  const s = t.snapshot(T + 65_000);
  assert.deepEqual([s.status, s.completed, s.next, s.overtime], ["finished", 1, "short", 40]);
  assert.deepEqual(t.ended, [{ mode: "focus", started: T / 1000, ended: T / 1000 + 25, planned_secs: 25, completed: true }]);
  assert.equal(t.update(T + 66_000), false, "only once");
});

test("pausing keeps the time left, also after opening the app again", () => {
  const t = new Timer(LENGTHS, "d");
  t.toggle(T);
  t.toggle(T + 10_000);
  const again = new Timer(LENGTHS, "d", JSON.parse(JSON.stringify(t.s)));
  assert.equal(again.snapshot(T + 900_000).remaining, 15);
  again.toggle(T + 900_000);
  assert.equal(again.update(T + 914_999), false);
  assert.equal(again.update(T + 915_000), true);
});

test("the long break comes after the chosen number, and what is skipped does not count", () => {
  const t = new Timer(LENGTHS, "d");
  let now = T;
  t.toggle(now); t.skip(now + 1000);
  assert.deepEqual([t.s.mode, t.s.completed, t.ended[0].completed], ["short", 0, false]);
  t.skip(now);
  for (let n = 1; n <= 4; n++) {
    assert.equal(t.s.mode, "focus");
    t.toggle(now); now += 25_000; t.update(now);
    assert.equal(t.next(), n === 4 ? "long" : "short");
    t.toggle(now); now += 15_000; t.update(now); t.skip(now);
  }
});

test("a new day starts without flowers but keeps an unfinished block", () => {
  const t = new Timer(LENGTHS, "a");
  t.toggle(T); t.update(T + 25_000);
  t.newDay("b");
  assert.deepEqual([t.s.status, t.s.mode, t.s.completed], ["idle", "focus", 0]);
  t.toggle(T); t.newDay("c");
  assert.equal(t.s.status, "running");
});

test("new lengths never touch a started block", () => {
  const t = new Timer(LENGTHS, "d");
  t.setLengths({ ...LENGTHS, focus: 40_000 });
  assert.equal(t.snapshot(T).remaining, 40);
  t.toggle(T); t.setLengths(LENGTHS);
  assert.equal(t.snapshot(T).remaining, 40);
});

test("calendar, day and streak", async () => {
  const h = new History(nothing);
  await h.add([focus(at("2026-02-28", "23:50")), focus(at("2026-03-01", "10:00")), focus(at("2026-03-01", "12:00")),
    focus(at("2026-03-01", "13:00"), false), { ...focus(at("2026-03-01", "14:00")), mode: "short" }]);
  await h.add([focus(at("2026-03-01", "10:00"))]);
  await h.saveNote("2026-03-05", "hello 🌼", 1);
  assert.deepEqual(h.month("2026-02", "").days, [{ day: "2026-02-28", count: 1, minutes: 25, note: false }]);
  assert.deepEqual(h.month("2026-03", "").days.map((d) => [d.day, d.count, d.note]), [["2026-03-01", 2, false], ["2026-03-05", 0, true]]);
  assert.equal(h.day("2026-03-01", "").minutes, 50);
  assert.equal(h.stats("2026-03-01").streak, 2);
  assert.equal(h.stats("2026-03-02").streak, 2, "today is not over");
  assert.equal(h.stats("2026-03-03").streak, 0);
  assert.equal(h.stats("2026-03-01").week.length, 7);
  await h.saveNote("2026-03-05", "  ", 2);
  assert.equal(h.day("2026-03-05", "").note, "");
});

test("only good copies are accepted", () => {
  const good = { app: "cozy-pomodoro", format: 1, notes: [{ day: "2026-01-01", text: "x", modified: 1 }], sessions: [focus(1)],
    profiles: [{ id: 1, name: " A ", focus: 999, short: 0, long: 10, every: 0 }], active: 1 };
  assert.deepEqual(read(JSON.stringify(good)).profiles[0], { id: 1, name: "A", focus: 180, short: 1, long: 10, every: 2 });
  const refused = (change: object, why: string) => assert.throws(() => read(JSON.stringify({ ...good, ...change })), (e) => e === why);
  refused({ format: 2 }, "newer");
  for (const bad of [{ app: "x" }, { profiles: [] }, { notes: [{ day: "x", text: "" }] }, { sessions: [{}] }, { notes: null }]) refused(bad, "other");
  assert.throws(() => read("no"), (e) => e === "other");
});

test("a copy keeps its good packs, and an old copy says nothing about them", () => {
  const base = { app: "cozy-pomodoro", format: 1, notes: [], sessions: [], profiles: [{ id: 1, name: "A", focus: 25, short: 5, long: 15, every: 4 }], active: 1 };
  const own = { app: "cozy-pomodoro-theme", format: 1, id: "x", name: "X", scenes: [] };
  assert.equal(read(JSON.stringify(base)).packs, undefined);
  assert.deepEqual(read(JSON.stringify({ ...base, packs: [own, { nope: 1 }, null] })).packs?.map((p) => p.id), ["x"]);
});
