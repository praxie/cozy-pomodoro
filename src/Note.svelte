<script lang="ts">
  import { onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { format, localToday } from "./journal";
  import { look, skin } from "./look.svelte";
  import NoteEditor from "./NoteEditor.svelte";
  import { scenes } from "./scenes";

  const appWindow = getCurrentWindow();
  let editor: NoteEditor;
  let day = $state(localToday());
  let shown = $state(localStorage.getItem("scene"));
  const scene = $derived(scenes.find((s) => s.id === shown) ?? scenes[0]);

  onMount(() => {
    // After midnight the note of the new day takes its place.
    const id = setInterval(() => (day = localToday()), 5_000);
    const stop = appWindow.onCloseRequested(() => editor.save());
    return () => { clearInterval(id); stop.then((f) => f()); };
  });
</script>

<svelte:window onstorage={() => (shown = localStorage.getItem("scene"))}
  onkeydown={(e) => { if (e.key === "Escape") appWindow.close(); }} />

<div class="note skin" style={skin(scene, look.night)}>
  <header data-tauri-drag-region>
    <h1 data-tauri-drag-region>{format(day, { weekday: "long", month: "short", day: "numeric" })}</h1>
    <button title="Close" aria-label="Close note" onclick={() => appWindow.close()}>
      <svg viewBox="0 0 24 24" width="14" height="14"><path d="m7 7 10 10M17 7 7 17" /></svg>
    </button>
  </header>
  <NoteEditor bind:this={editor} {day} placeholder="What are you working on?" focus />
</div>

<style>
  .note { height: 100%; display: flex; flex-direction: column; padding: 0 9px 5px; border-radius: 26px; overflow: hidden; }
  header { display: flex; align-items: center; justify-content: space-between; margin: 0 -9px 9px; padding: 0 9px 0 17px; height: 38px; flex: none; background: var(--accent); color: var(--on-accent); }
  /* The only field here, so the caret is enough to show where you write. */
  .note :global(textarea:focus) { outline: none; }
  h1 { margin: 0; font-size: 15px; font-weight: 500; }
  button { width: 26px; height: 26px; border-radius: 50%; display: grid; place-items: center; }
  button:hover { background: color-mix(in srgb, var(--on-accent) 22%, transparent); }
  button:focus-visible { outline-color: var(--on-accent); outline-offset: -2px; }
</style>
