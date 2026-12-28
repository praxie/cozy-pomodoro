<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { fade } from "svelte/transition";
  import { listen } from "@tauri-apps/api/event";
  import Flower from "../src/Flower.svelte";
  import Journal from "../src/Journal.svelte";
  import { format, localToday } from "../src/journal";
  import { look, skin } from "../src/look.svelte";
  import NoteEditor from "../src/NoteEditor.svelte";
  import Scene from "../src/Scene.svelte";
  import { scenesFor } from "../src/scenes";
  import { act, clock, connect, timer } from "../src/timer.svelte";
  import Settings from "./Settings.svelte";

  const CHANGE_EVERY = 8 * 60_000;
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

  let sheet = $state<"settings" | "journal" | "note" | null>(null);
  let alertFailed = $state(false);
  let day = $state(localToday());
  const justDone = $derived(finished && timer.mode === "focus");
  const soft = (duration: number) => ({ duration: look.calm ? 0 : duration });
  /** The sheets are drawn for the small window of the Windows app, so they grow to the width of the phone. */
  let width = $state(innerWidth);
  const zoom = $derived(Math.min(1.35, Math.max(0.9, width / 340)));
  /** What the keyboard leaves free. */
  let height = $state(innerHeight);

  onMount(() => {
    const stops = [connect(), listen("open-note", () => (sheet = "note")),
      listen<boolean>("alert-failed", (e) => (alertFailed = e.payload))];
    const view = visualViewport;
    const fit = () => { height = view?.height ?? innerHeight; width = innerWidth; scrollTo(0, 0); };
    fit();
    view?.addEventListener("resize", fit);
    const id = setInterval(() => (day = localToday()), 5_000);
    return () => { clearInterval(id); view?.removeEventListener("resize", fit); for (const stop of stops) stop.then((f) => f()); };
  });
  $effect(() => { document.querySelector("meta[name=theme-color]")?.setAttribute("content", look.night ? scene.night.tint : scene.tint); });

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

<main class="skin" style={skin(scene, look.night)} style:height="{height}px">
  <div class="home" inert={sheet !== null}>
    <div class="picture" data-scene={scene.id}>
      {#key `${scene.id} ${look.night}`}
        <div class="layer" transition:fade={soft(600)}>
          <Scene {scene} night={look.night} still={look.calm} lively={timer.status === "running" && !look.calm} sharpest={1.5} />
        </div>
      {/key}
      <nav>
        <button aria-label="Journal" onclick={() => (sheet = "journal")}>
          <svg viewBox="0 0 24 24" width="21" height="21"><rect x="4" y="5" width="16" height="15" rx="4" /><path d="M4 10.5h16M9 3v4M15 3v4" /></svg>
        </button>
        <button aria-label="Change picture" onclick={() => turns[timer.mode]++}>
          <svg viewBox="0 0 24 24" width="21" height="21"><path d="M4 11a8 8 0 0 1 14-4l2 2M20 4v5h-5M20 13a8 8 0 0 1-14 4l-2-2M4 20v-5h5" /></svg>
        </button>
        <span></span>
        <button aria-label="Settings" onclick={() => (sheet = "settings")}>
          <svg viewBox="0 0 24 24" width="21" height="21"><path d="M4 7h9M19 7h1M4 17h1M11 17h9" /><circle cx="16" cy="7" r="2.6" /><circle cx="8" cy="17" r="2.6" /></svg>
        </button>
      </nav>
      <button class={["pill", { wave: justDone }]} onclick={() => (sheet = "note")}>
        <svg viewBox="0 0 24 24" width="16" height="16"><path d="M4 20l1.2-4.8L16.5 4 20 7.5 8.8 18.8z" /></svg>Write a note
      </button>
    </div>

    <section>
      <h1>{#key title}<span in:fade={soft(350)}>{title}</span>{/key}</h1>
      <div class="time" role="timer" aria-label={time}>
        {#each (finished ? `+${clock(timer.overtime)}` : time) as char}<span class={{ narrow: char === ":" }}>{char}</span>{/each}
      </div>
      <div class="controls">
        <button class="round" aria-label="Reset" onclick={() => act("reset")}>
          <svg viewBox="0 0 24 24" width="24" height="24"><path d="M5 12a7 7 0 1 0 2.5-5.4L5 9M5 4v5h5" /></svg>
        </button>
        <button class="main" onclick={() => act("toggle")}>{action}</button>
        <button class="round" aria-label="Skip" onclick={() => act("skip")}>
          <svg viewBox="0 0 24 24" width="24" height="24"><path d="m6 6 9 6-9 6zM18.5 6v12" /></svg>
        </button>
      </div>
      <div class="flowers" role="img" aria-label="{flowers} of {timer.every} pomodoros before the long break">
        {#each { length: timer.every } as _, i}<Flower size={24} bloom={i < flowers} pop />{/each}
      </div>
      <p role="status">{alertFailed && timer.status === "running" ? "No connection, so there is no alert for this block." : ""}</p>
    </section>
  </div>

  {#if sheet}
    <div class="sheets" style:zoom>
      <div class="inner">
        {#if sheet === "settings"}
          <Settings waiting={timer.status !== "idle"} close={() => (sheet = null)} />
        {:else if sheet === "journal"}
          <Journal completed={timer.completed} close={() => (sheet = null)} />
        {:else}
          <div class="note" role="dialog" aria-label="Note for today">
            <header>
              <h2>{format(day, { weekday: "long", month: "short", day: "numeric" })}</h2>
              <button onclick={() => (sheet = null)}>Done</button>
            </header>
            <NoteEditor {day} placeholder="What are you working on?" focus />
          </div>
        {/if}
      </div>
    </div>
  {/if}
</main>

<style>
  main { position: fixed; inset: 0 0 auto; overflow: hidden; }
  .home { height: 100%; min-height: 500px; display: flex; flex-direction: column; }
  .picture { position: relative; flex: none; height: min(54%, 118vw); overflow: hidden; }
  /* The pictures are 9:8 and their sides can go. */
  .layer { position: absolute; top: 0; left: 50%; height: 100%; min-width: 100%; aspect-ratio: 9 / 8; transform: translateX(-50%); }
  nav { position: absolute; inset: calc(env(safe-area-inset-top) + 10px) 14px auto; display: flex; gap: 9px; }
  nav span { flex: 1; }
  nav button, .pill { background: color-mix(in srgb, var(--paper) 88%, transparent); }
  nav button { width: 44px; height: 44px; border-radius: 50%; display: grid; place-items: center; }
  .pill { position: absolute; bottom: 32px; right: 16px; display: flex; align-items: center; gap: 7px; height: 44px; padding: 0 18px; border-radius: 22px; font-size: 16px; }
  .wave { animation: wave 0.7s ease-in-out 0.4s 3; }
  @keyframes wave { 25% { transform: rotate(-5deg) scale(1.06); } 75% { transform: rotate(5deg) scale(1.06); } }

  section { position: relative; flex: 1; display: flex; flex-direction: column; align-items: center; justify-content: center; padding: 0 16px calc(env(safe-area-inset-bottom) + 6px); }
  section::before {
    content: ""; position: absolute; left: 0; right: 0; top: -17px; height: 18px; pointer-events: none;
    background: radial-gradient(circle at 50% 100%, var(--tint) 17.5px, transparent 18px) 50% 0 / 36px 18px repeat-x;
  }
  h1 { font-size: 20px; font-weight: 500; line-height: 1.2; margin: 0; color: var(--accent); }
  .time { font-size: min(84px, 21vw); font-weight: 600; line-height: 1.1; display: flex; }
  .time span { width: 0.62em; text-align: center; }
  .time .narrow { width: 0.3em; }
  .controls { display: flex; align-items: center; gap: 18px; margin-top: 10px; }
  .main { background: var(--accent); color: var(--on-accent); font-size: 21px; min-width: 164px; height: 56px; padding: 0 24px; border-radius: 28px; white-space: nowrap; }
  .round { width: 50px; height: 50px; border-radius: 50%; flex: none; display: grid; place-items: center; background: color-mix(in srgb, var(--paper) 75%, transparent); color: var(--accent); }
  .main:active, .round:active { transform: scale(0.95); }
  .flowers { display: flex; gap: 10px; margin-top: 20px; }
  p { margin: 8px 0 0; min-height: 18px; font-size: 14px; text-align: center; }

  .sheets { position: absolute; inset: 0; z-index: 5; background: var(--tint); }
  .inner { position: absolute; inset: env(safe-area-inset-top) 0 env(safe-area-inset-bottom); }
  .note { height: 100%; display: flex; flex-direction: column; padding: 14px 16px 6px; }
  header { display: flex; align-items: center; justify-content: space-between; margin-bottom: 12px; }
  h2 { margin: 0 4px; font-size: 17px; font-weight: 600; }
  header button { height: 34px; padding: 0 16px; border-radius: 17px; font-size: 15px; background: var(--accent); color: var(--on-accent); }
</style>
