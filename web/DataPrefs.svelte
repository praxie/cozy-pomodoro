<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { localToday, pomodoros } from "../src/journal";
  import type { Copy } from "./copy";

  let picked = $state.raw<Copy | null>(null);
  let undo = $state(false);
  let message = $state("");
  let error = $state(false);
  const done = $derived(picked?.sessions.filter((s) => s.mode === "focus" && s.completed).length ?? 0);
  const say = (text: string, bad = false) => { message = text; error = bad; };

  async function copy() {
    say("");
    try {
      const file = new File([await invoke<string>("copy")], `Cozy Pomodoro ${localToday()}.json`, { type: "application/json" });
      if (navigator.canShare?.({ files: [file] })) {
        try { return await navigator.share({ files: [file] }); }
        catch (e) { if ((e as Error)?.name === "AbortError") return; }
      }
      const link = document.createElement("a");
      link.href = URL.createObjectURL(file);
      link.download = file.name;
      document.body.append(link);
      link.click();
      link.remove();
      setTimeout(() => URL.revokeObjectURL(link.href), 60_000);
    } catch (e) {
      console.error(e);
      say("Couldn't make the copy. Please try again.", true);
    }
  }
  async function open(input: HTMLInputElement) {
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    say("");
    try { picked = await invoke<Copy>("read_copy", { text: await file.text() }); }
    catch (e) { say(e === "newer" ? "That copy is from a newer version of the app." : "That file isn't a copy from this app, or it's damaged.", true); }
  }
  async function change(command: string, args: Record<string, unknown>, text: string) {
    try { await invoke(command, args); say(text); }
    catch (e) { console.error(e); say("It didn't work. Nothing has changed.", true); }
    picked = null;
    undo = await invoke<boolean>("can_undo");
  }
  onMount(async () => { undo = await invoke<boolean>("can_undo"); });
</script>

<div class="card box">
  <h3>Save a copy</h3>
  <p>Your notes and history are only on this phone. Save a copy in Files, iCloud Drive or Google Drive now and then.</p>
  <div class="buttons"><button class="main" onclick={copy}>Save a copy</button></div>
</div>
<div class="card box">
  <h3>Restore from a copy</h3>
  {#if picked}
    <p>This copy has {picked.notes.length} {picked.notes.length === 1 ? "note" : "notes"} and {pomodoros(done)}. It replaces what is in the app now.</p>
    <div class="buttons">
      <button onclick={() => (picked = null)}>Cancel</button>
      <button class="main" onclick={() => change("restore_copy", { copy: picked }, "Everything is back.")}>Restore</button>
    </div>
  {:else}
    <p>New phone? Bring back your notes, history, profiles and scene packs. Copies from the Windows app don't work here.</p>
    <div class="buttons">
      <label class="pick">Choose a copy<input type="file" accept=".json,application/json" onchange={(e) => open(e.currentTarget)} /></label>
      {#if undo}<button onclick={() => change("undo_restore", {}, "Back to how it was before.")}>Undo</button>{/if}
    </div>
  {/if}
</div>
<p class={["status", { error }]} role="status">{message}</p>

<style>
  .card.box.box { padding: 13px 14px; margin-bottom: 10px; }
  h3 { margin: 0; font-size: 15px; font-weight: 500; }
  p { margin: 6px 0 0; font-size: 13.5px; line-height: 1.4; }
  .buttons { display: flex; gap: 6px; margin-top: 10px; }
  button, .pick { display: inline-flex; align-items: center; height: 34px; padding: 0 15px; border-radius: 17px; background: var(--tint); color: var(--accent); font-size: 14px; }
  .main { background: var(--accent); color: var(--on-accent); }
  /* Invisible instead of hidden, so the label can still be reached. */
  .pick { position: relative; overflow: hidden; }
  .pick input { position: absolute; inset: 0; opacity: 0; font-size: 16px; }
  .status { margin: 0; text-align: center; }
  .error { color: var(--warn); }
</style>
