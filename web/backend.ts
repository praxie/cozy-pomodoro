/** What Rust does on Windows, done in the browser: the timer, the choices, the notes and the history. */
import { localToday } from "../src/journal";
import type { Choice } from "../src/night";
import type { Snapshot } from "../src/timer.svelte";
import { dropPack, putPack, readPacks, replacePacks } from "../src/theme-db";
import type { ThemePack } from "../src/theme-pack";
import * as alerts from "./alerts";
import { cleaned, read, type Copy, type Profile } from "./copy";
import { openDisk } from "./disk";
import { History } from "./history";
import { chime, unlock } from "./sound";
import { emit } from "./tauri/event";
import { Timer, type Ended, type Lengths, type Saved } from "./timer";

export type Prefs = { volume: number; notify: boolean; awake: boolean; look: Choice; calm: boolean };
/** Kept in localStorage: writing there is immediate, and an iPhone may stop the page at any moment. */
type Kept = { profiles: Profile[]; active: number; prefs: Prefs; timer: Saved | null; /** Not in the history yet. */ ended: Ended[] };

const KEY = "cozy-pomodoro";
const kept: Kept = {
  profiles: [{ id: 1, name: "Study", focus: 25, short: 5, long: 15, every: 4 }, { id: 2, name: "Deep work", focus: 50, short: 10, long: 20, every: 4 }],
  active: 1,
  prefs: { volume: 60, notify: false, awake: true, look: "auto", calm: false },
  timer: null, ended: [],
};
try {
  const saved = JSON.parse(localStorage.getItem(KEY) ?? "{}") as Partial<Kept>;
  Object.assign(kept, saved, { prefs: { ...kept.prefs, ...saved.prefs } });
} catch (e) { console.error("saved data", e); }

const active = () => kept.profiles.find((p) => p.id === kept.active) ?? kept.profiles[0];
/** ?seconds=10,5,8 shortens the blocks for testing. */
const test = new URLSearchParams(location.search).get("seconds")?.split(",").map(Number);
function lengths(): Lengths {
  const { focus, short, long, every } = active();
  const [f, s, l] = test?.length === 3 ? test.map((n) => n / 60) : [focus, short, long];
  return { focus: f * 60_000, short: s * 60_000, long: l * 60_000, every };
}

const timer = new Timer(lengths(), localToday(), kept.timer);
let history: History;
let shown: Snapshot | undefined;

function save() {
  kept.timer = timer.s;
  localStorage.setItem(KEY, JSON.stringify(kept));
}
/** Blocks wait in localStorage until the history has them. */
async function file() {
  if (!kept.ended.length || !history) return;
  const now = [...kept.ended];
  await history.add(now);
  kept.ended = kept.ended.filter((e) => !now.includes(e));
  save();
}

let screen: WakeLockSentinel | undefined;
/** The screen stays on while a block runs. The phone lets go of it whenever the app is left. */
async function keepAwake() {
  const wanted = kept.prefs.awake && timer.s.status === "running" && !document.hidden;
  if (wanted === !!(screen && !screen.released)) return;
  if (!wanted) { await screen?.release(); screen = undefined; return; }
  screen = await navigator.wakeLock?.request("screen");
}

/** The server gets news only when the end of the block is a different one. */
let planned = 0;
function plan() {
  if (!alerts.alertsPossible) return;
  const end = kept.prefs.notify && timer.s.status === "running" ? timer.s.end : 0;
  if (end === planned) return;
  planned = end;
  const next = timer.next();
  const job = end ? alerts.schedule(end, next === "focus" ? "read" : next === "long" ? "nap" : "break") : alerts.cancel();
  job.then(() => emit("alert-failed", false), (e) => {
    console.error(e);
    if (planned !== end) return;
    // The next change tries again.
    planned = -1;
    if (end) emit("alert-failed", true);
  });
}

/** Runs a change, tells the screen if anything it shows is different, and saves. */
async function change(f?: () => void) {
  const now = Date.now();
  const mode = timer.s.mode;
  const finished = timer.update(now);
  if (finished) {
    // Late means that the phone was locked, and the alert has already come.
    if (now - timer.s.end < 2000 && !document.hidden) chime(mode === "focus" ? "focus" : "rest", kept.prefs.volume);
  }
  f?.();
  const state = timer.snapshot(Date.now());
  const different = JSON.stringify(state) !== JSON.stringify(shown);
  if (f || finished) {
    kept.ended.push(...timer.ended.splice(0));
    save();
    plan();
    void keepAwake().catch((e) => console.warn("screen", e));
    await file().catch((e) => console.error("history", e));
  }
  if (different) emit("timer", shown = state);
}

const settings = () => ({ profiles: kept.profiles.map((p) => ({ ...p })), active: active().id });
async function edit(f: () => void) {
  f();
  await change(() => timer.setLengths(lengths()));
  return settings();
}

const everything = async (): Promise<Copy> => ({
  app: "cozy-pomodoro", format: 1, notes: [...history.notes.values()], sessions: [...history.sessions.values()],
  profiles: kept.profiles, active: kept.active, packs: await readPacks() as ThemePack[],
});
let before: Copy | undefined;
async function bringBack(copy: Copy) {
  const own = structuredClone(await everything());
  await history.replace(copy.notes, copy.sessions);
  // A copy from before there were packs leaves them as they are.
  if (copy.packs) { await replacePacks(copy.packs); emit("packs"); }
  before = own;
  await edit(() => { kept.profiles = copy.profiles; kept.active = copy.active; });
}

export const commands: Record<string, (args: any) => unknown> = {
  snapshot: () => timer.snapshot(Date.now()),
  toggle: () => { unlock(); return change(() => timer.toggle(Date.now())); },
  skip: () => change(() => timer.skip(Date.now())),
  reset: () => change(() => timer.reset(Date.now())),

  settings,
  select_profile: ({ id }) => edit(() => { kept.active = id; }),
  save_profile: ({ profile }) => edit(() => {
    const p = cleaned(profile);
    if (!p.id) p.id = Math.max(0, ...kept.profiles.map((x) => x.id)) + 1;
    const at = kept.profiles.findIndex((x) => x.id === p.id);
    kept.profiles.splice(at < 0 ? kept.profiles.length : at, 1, p);
    kept.active = p.id;
  }),
  delete_profile: ({ id }) => edit(() => { if (kept.profiles.length > 1) kept.profiles = kept.profiles.filter((p) => p.id !== id); }),

  packs: async () => (await readPacks()).map((p) => JSON.stringify(p)),
  save_pack: ({ pack }) => putPack(JSON.parse(pack)),
  delete_pack: ({ id }) => dropPack(id),

  prefs: () => ({ ...kept.prefs, taken: [] }),
  set_prefs: async ({ prefs }) => {
    if (prefs.notify && !kept.prefs.notify) await alerts.turnOn();
    const { volume, notify, awake, look, calm } = { ...kept.prefs, ...prefs };
    kept.prefs = { volume, notify, awake, look, calm };
    await change(() => {});
    emit("prefs", kept.prefs);
    return { ...kept.prefs, taken: [] };
  },
  play_chime: ({ volume }) => { unlock(); chime("focus", volume); },

  journal_month: ({ month }) => history.month(month, localToday()),
  journal_day: ({ day }) => history.day(day, localToday()),
  journal_stats: () => history.stats(localToday()),
  save_note: async ({ day, text }) => { await history.saveNote(day, text, Math.floor(Date.now() / 1000)); emit("note-saved", day); },
  open_note: () => emit("open-note"),

  copy: async () => JSON.stringify(await everything()),
  read_copy: ({ text }) => read(text),
  restore_copy: ({ copy }) => bringBack(copy),
  can_undo: () => !!before,
  undo_restore: async () => { if (before) { await bringBack(before); before = undefined; } },
};

export async function start() {
  history = new History(await openDisk());
  await history.open();
  // Asks the browser not to clear it when space runs low.
  void navigator.storage?.persist?.().catch(() => {});
  const back = async () => {
    // A block may have ended yesterday, so it is counted before the day changes.
    await change();
    await change(() => timer.newDay(localToday()));
  };
  await back();
  setInterval(() => { if (!document.hidden) void change(); }, 250);
  document.addEventListener("visibilitychange", () => {
    if (!document.hidden) return void back();
    // Leaving a note saves it.
    (document.activeElement as HTMLElement | null)?.blur?.();
    save();
  });
}

