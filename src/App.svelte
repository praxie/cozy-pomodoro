<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { fade } from "svelte/transition";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import Flower from "./Flower.svelte";
  import Journal from "./Journal.svelte";
  import Menu, { type MenuItem } from "./Menu.svelte";
  import Scene from "./Scene.svelte";
  import { look, skin } from "./look.svelte";
  import { scenesFor } from "./scenes";
  import Settings from "./Settings.svelte";
  import Update from "./Update.svelte";
  import type { Found } from "./update";
  import { act, clock, connect, timer } from "./timer.svelte";

  const CHANGE_EVERY = 8 * 60_000;
  const appWindow = getCurrentWindow();
  /** Each kind of block takes turns through its own pictures. */
  const turns = $state({ focus: 0, short: 0, long: 0 });
  const available = $derived(scenesFor(timer.mode));
  const scene = $derived(available[turns[timer.mode] % available.length]);
  const finished = $derived(timer.status === "finished");
  const time = $derived(clock(timer.remaining));
  /** Flowers earned towards the next long break. */
  const flowers = $derived(timer.mode === "long" || (finished && timer.next === "long") ? timer.every : timer.completed % timer.every);

  const titles = { focus: "Study time", short: "Break time", long: "Sleepy time" };
  const nextWords = { focus: "Back to reading", short: "Take a break", long: "Take a nap" };
  const title = $derived(timer.status === "paused" ? "Paused" : finished ? "All done, no rush!" : titles[timer.mode]);
  const action = $derived(
    timer.status === "running" ? "Pause"
    : timer.status === "paused" ? "Resume"
    : finished ? nextWords[timer.next] : "Start");

  let menu = $state<{ x: number; y: number } | null>(null);
  let sheet = $state<"settings" | "journal" | null>(null);
  /** The note of today is open beside this window. */
  let noteOpen = $state(false);
  let found = $state<Found | null>(null);
  let updating = $state(false);
  /** Never in the middle of a block. */
  const offerUpdate = $derived(found && (timer.status === "idle" || finished));
  const covered = $derived(sheet !== null || updating);
  /** Right after a pomodoro the note button waves, in case there is something to write down. */
  const justDone = $derived(finished && timer.mode === "focus");
  /** Fade length, or none when things should stay calm. */
  const soft = (duration: number) => ({ duration: look.calm ? 0 : duration });
  // The mini window shows the same picture.
  $effect(() => localStorage.setItem("scene", scene.id));
  const changePicture = () => turns[timer.mode]++;
  const items: MenuItem[] = $derived([
    { label: action, run: () => act("toggle") },
    { label: "Skip", run: () => act("skip") },
    { label: "Reset", run: () => act("reset") },
    "line",
    { label: "Change picture", run: changePicture },
    { label: "Mini window", run: () => act("toggle_mini") },
    { label: noteOpen ? "Close note" : "Write a note", run: () => invoke("toggle_note") },
    { label: "Journal", run: () => (sheet = "journal") },
    { label: "Settings", run: () => (sheet = "settings") },
    "line",
    { label: "Minimize", run: () => appWindow.minimize() },
    { label: "Hide", run: () => appWindow.close() },
    { label: "Quit", run: () => invoke("quit") },
  ]);

  onMount(() => {
    const stops = [connect(), listen<string>("open", (e) => (sheet = e.payload === "journal" ? "journal" : "settings")),
      listen<boolean>("note", (e) => (noteOpen = e.payload)),
      listen<Found>("update", (e) => (found = e.payload))];
    invoke<Found | null>("update_found").then((f) => (found ??= f));
    return () => { for (const stop of stops) stop.then((f) => f()); };
  });
  // A different picture for every block.
  let shownMode = timer.mode;
  $effect.pre(() => {
    if (timer.mode === shownMode) return;
    const left = shownMode;
    shownMode = timer.mode;
    untrack(() => turns[left]++);
  });
  $effect(() => {
    if (timer.status !== "running") return;
    const id = setInterval(() => turns[timer.mode]++, CHANGE_EVERY);
    return () => clearInterval(id);
  });
</script>

<svelte:window oncontextmenu={(e) => (menu = { x: e.clientX, y: e.clientY })} />

<main class="skin" style={skin(scene, look.night)}>
  <div class="picture" inert={covered} data-scene={scene.id}>
    {#key `${scene.id} ${look.night}`}
      <div class="layer" transition:fade={soft(600)}>
        <Scene {scene} night={look.night} still={look.calm} lively={timer.status === "running" && !look.calm} />
      </div>
    {/key}
    <div class="grab" data-tauri-drag-region></div>
    <nav>
      <button title="Change picture" aria-label="Change picture" onclick={changePicture}>
        <svg viewBox="0 0 24 24" width="16" height="16"><path d="M4 11a8 8 0 0 1 14-4l2 2M20 4v5h-5M20 13a8 8 0 0 1-14 4l-2-2M4 20v-5h5" /></svg>
      </button>
      <button title="Mini window" aria-label="Mini window" onclick={() => act("toggle_mini")}>
        <svg viewBox="0 0 24 24" width="16" height="16"><rect x="3" y="4" width="18" height="16" rx="4" /><path d="M13 14h4" /></svg>
      </button>
      <button title="Journal" aria-label="Journal" onclick={() => (sheet = "journal")}>
        <svg viewBox="0 0 24 24" width="16" height="16"><rect x="4" y="5" width="16" height="15" rx="4" /><path d="M4 10.5h16M9 3v4M15 3v4" /></svg>
      </button>
      <button title="Settings" aria-label="Settings" onclick={() => (sheet = "settings")}>
        <svg viewBox="0 0 24 24" width="16" height="16"><path d="M4 7h9M19 7h1M4 17h1M11 17h9" /><circle cx="16" cy="7" r="2.6" /><circle cx="8" cy="17" r="2.6" /></svg>
      </button>
      <span></span>
      <button title="Minimize" aria-label="Minimize" onclick={() => appWindow.minimize()}>
        <svg viewBox="0 0 24 24" width="16" height="16"><path d="M6 12h12" /></svg>
      </button>
      <button title="Hide next to the clock" aria-label="Hide" onclick={() => appWindow.close()}>
        <svg viewBox="0 0 24 24" width="16" height="16"><path d="m7 7 10 10M17 7 7 17" /></svg>
      </button>
    </nav>
    {#if offerUpdate}
      <button class="pill new" transition:fade={soft(200)} onclick={() => (updating = true)}>New version</button>
    {/if}
    <button class={["pill write", { wave: justDone && !noteOpen }]} aria-pressed={noteOpen} onclick={() => invoke("toggle_note")}>
      <svg viewBox="0 0 24 24" width="13" height="13"><path d="M4 20l1.2-4.8L16.5 4 20 7.5 8.8 18.8z" /></svg>
      {noteOpen ? "Close note" : "Write a note"}
    </button>
  </div>

  <section inert={covered} data-tauri-drag-region>
    <h1 data-tauri-drag-region>{#key title}<span in:fade={soft(350)}>{title}</span>{/key}</h1>
    <div class="time" role="timer" aria-label={time} data-tauri-drag-region>
      {#each (finished ? `+${clock(timer.overtime)}` : time) as char}<span class={{ narrow: char === ":" }}>{char}</span>{/each}
    </div>
    <div class="controls">
      <button class="round" title="Start this block again" aria-label="Reset" onclick={() => act("reset")}>
        <svg viewBox="0 0 24 24" width="19" height="19"><path d="M5 12a7 7 0 1 0 2.5-5.4L5 9M5 4v5h5" /></svg>
      </button>
      <button class="main" onclick={() => act("toggle")}>{action}</button>
      <button class="round" title="Skip to the next block" aria-label="Skip" onclick={() => act("skip")}>
        <svg viewBox="0 0 24 24" width="19" height="19"><path d="m6 6 9 6-9 6zM18.5 6v12" /></svg>
      </button>
    </div>
    <div class="flowers" role="img" aria-label="{flowers} of {timer.every} pomodoros before the long break" title="{timer.completed} finished today">
      {#each { length: timer.every } as _, i}<Flower bloom={i < flowers} pop />{/each}
    </div>
  </section>

  {#if sheet === "settings"}
    <Settings waiting={timer.status !== "idle"} close={() => (sheet = null)} />
  {:else if sheet === "journal"}
    <Journal completed={timer.completed} close={() => (sheet = null)} />
  {/if}
  {#if updating && found}<Update {found} close={() => (updating = false)} />{/if}
  {#if menu}<Menu {...menu} {items} close={() => (menu = null)} />{/if}
</main>

<style>
  main { position: relative; height: 100%; display: flex; flex-direction: column; border-radius: 30px; overflow: hidden; }
  .picture { position: relative; height: 302px; flex: none; }
  .layer, .grab { position: absolute; inset: 0; }

  nav { position: absolute; inset: 12px 12px auto; display: flex; gap: 6px; opacity: 0; transition: opacity 0.2s; pointer-events: none; }
  main:hover nav, nav:focus-within { opacity: 1; }
  nav span { flex: 1; }
  nav button { pointer-events: auto; width: 30px; height: 30px; border-radius: 50%; display: grid; place-items: center; background: color-mix(in srgb, var(--paper) 88%, transparent); }
  nav button:hover { background: var(--paper); }

  .pill { position: absolute; bottom: 23px; display: flex; align-items: center; gap: 5px; height: 29px; padding: 0 12px; border-radius: 15px; font-size: 13.5px; background: color-mix(in srgb, var(--paper) 88%, transparent); }
  .wave { animation: wave 0.7s ease-in-out 0.4s 3; }
  @keyframes wave { 25% { transform: rotate(-5deg) scale(1.06); } 75% { transform: rotate(5deg) scale(1.06); } }
  .write { right: 13px; }
  .new { left: 13px; color: var(--accent); }
  .pill:hover { background: var(--paper); }

  section { position: relative; flex: 1; display: flex; flex-direction: column; align-items: center; padding-top: 2px; }
  /* Scalloped edge, so the picture melts into the panel like a cloud. */
  section::before {
    content: ""; position: absolute; left: 0; right: 0; top: -13px; height: 14px; pointer-events: none;
    background: radial-gradient(circle at 50% 100%, var(--tint) 13.5px, transparent 14px) 50% 0 / 28.33px 14px repeat-x;
  }
  h1 span { pointer-events: none; }
  h1 { font-size: 16px; font-weight: 500; line-height: 1.2; margin: 0; color: var(--accent); }
  .time { font-size: 54px; font-weight: 600; line-height: 1.08; display: flex; }
  .time span { width: 0.62em; text-align: center; }
  .time .narrow { width: 0.3em; }
  .controls { display: flex; align-items: center; gap: 12px; margin-top: 5px; }
  .main { background: var(--accent); color: var(--on-accent); font-size: 17px; min-width: 132px; height: 42px; padding: 0 20px; border-radius: 21px; }
  .round { width: 36px; height: 36px; border-radius: 50%; display: grid; place-items: center; background: color-mix(in srgb, var(--paper) 75%, transparent); color: var(--accent); }
  .main:hover { filter: brightness(1.1); }
  .round:hover { background: var(--paper); }
  .main:active, .round:active { transform: scale(0.95); }
  .flowers { display: flex; gap: 7px; margin-top: 11px; }
</style>
