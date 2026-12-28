<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import Scene from "./Scene.svelte";
  import { look, skin } from "./look.svelte";
  import { scenesFor } from "./scenes";
  import { act, clock, connect, timer } from "./timer.svelte";

  onMount(() => {
    const stop = connect();
    return () => { stop.then((f) => f()); };
  });
  const words = { idle: "Start", running: "Pause", paused: "Resume", finished: "Next" };
  /** The picture of the main window, which tells it here. */
  let shown = $state(localStorage.getItem("scene"));
  const scene = $derived(scenesFor(timer.mode).find((s) => s.id === shown) ?? scenesFor(timer.mode)[0]);
</script>

<!-- Too small for our own menu, so it opens the same one as the tray icon. -->
<svelte:window onstorage={() => (shown = localStorage.getItem("scene"))} oncontextmenu={() => invoke("native_menu")} />

<div class="mini skin" data-tauri-drag-region style={skin(scene, look.night)}>
  <div class="face"><Scene {scene} night={look.night} still={look.calm} lively={timer.status === "running" && !look.calm} crop /></div>
  <div class="text" data-tauri-drag-region>
    <strong data-tauri-drag-region>
      {timer.status === "finished" ? `+${clock(timer.overtime)}` : clock(timer.remaining)}
    </strong>
    <button class="go" onclick={() => act("toggle")}>{words[timer.status]}</button>
  </div>
  <button class="close" aria-label="Close mini window" onclick={() => act("toggle_mini")}>
    <svg viewBox="0 0 24 24" width="13" height="13"><path d="m7 7 10 10M17 7 7 17" /></svg>
  </button>
</div>

<style>
  .mini { height: 100%; display: flex; align-items: center; border-radius: 42px; padding: 6px; }
  .face { height: 72px; width: 72px; border-radius: 50%; overflow: hidden; pointer-events: none; flex: none; }
  .text { flex: 1; display: flex; flex-direction: column; align-items: center; gap: 4px; padding-right: 12px; }
  strong { font-size: 27px; font-weight: 600; line-height: 1; font-variant-numeric: tabular-nums; }
  .go { font-size: 14px; height: 25px; padding: 0 16px; border-radius: 13px; background: var(--accent); color: var(--on-accent); }
  .go:hover { filter: brightness(1.1); }
  .close { position: absolute; top: 9px; right: 22px; width: 20px; height: 20px; border-radius: 50%; display: grid; place-items: center; color: var(--accent); opacity: 0; }
  .mini:hover .close, .close:focus-visible { opacity: 1; background: var(--paper); }
</style>
