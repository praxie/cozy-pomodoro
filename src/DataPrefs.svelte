<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { dayOf, format, localToday, pomodoros } from "./journal";

  type View = { folder: string | null; last: number | null; failed: boolean; undo: boolean };
  type Summary = { notes: number; pomodoros: number; last_day: string | null };

  let view = $state<View | null>(null);
  /** A copy that was picked and waits for a yes. */
  let picked = $state<Summary | null>(null);
  let busy = $state(false);
  let message = $state("");
  let error = $state(false);
  let yes = $state<HTMLButtonElement>();

  const short = (day: string) => format(day, { month: "short", day: "numeric", year: "numeric" });
  /** Only the end of the path fits. The rest shows on hover. */
  const place = $derived(view?.folder?.split(/[\\/]/).filter(Boolean).slice(-2).join(" › "));
  const last = $derived.by(() => {
    if (!view?.last) return "The first copy is made when there is something to keep.";
    const at = new Date(view.last * 1000);
    const day = dayOf(at);
    return `Last copy: ${day === localToday() ? "today" : short(day)}, ${at.toLocaleTimeString("en", { hour: "numeric", minute: "2-digit" })}`;
  });

  async function run<T>(command: string, failure: string): Promise<T | undefined> {
    if (busy) return;
    busy = true;
    message = "";
    error = false;
    try {
      return await invoke<T>(command);
    } catch (e) {
      console.error(command, e);
      error = true;
      message = e === "newer" ? "That copy is from a newer version. Update the app first."
        : e === "other" ? "That file isn't a copy from this app, or it's damaged." : failure;
    } finally {
      busy = false;
    }
  }
  async function change(command: string, failure: string, done = "") {
    const next = await run<View>(command, failure);
    // Even after a failure something may be different, like the folder.
    view = next ?? await invoke<View>("data_view");
    if (next) message = done;
  }
  const choose = () => change("choose_copy_folder", "Couldn't save a copy there. Try another folder.");
  const now = () => change("copy_now", "Couldn't reach that folder.", view?.last ? "Copied." : "");
  async function pick() { picked = (await run<Summary | null>("pick_copy", "Couldn't open that file. Please try again.")) ?? null; }
  async function restore() {
    await change("restore_copy", "It didn't work. Nothing has changed.", "Everything is back.");
    picked = null;
  }
  const undo = () => change("undo_restore", "It didn't work. Nothing has changed.", "Back to how it was before.");

  $effect(() => { if (picked) yes?.focus(); });
  onMount(async () => { view = await invoke("data_view"); });
</script>

{#if view}
  <div class="card box">
    <h3>Daily copy</h3>
    {#if view.folder}
      <p class="place" title={view.folder}>{place}</p>
      <p class={{ warn: view.failed }}>{view.failed ? "The app can't reach this folder. " : ""}{last}</p>
      <div class="buttons">
        <button class="soft" disabled={busy} onclick={now}>Copy now</button>
        <button class="soft" disabled={busy} onclick={choose}>Change</button>
        <button class="soft" disabled={busy} onclick={() => change("stop_copies", "Couldn't save that. Please try again.")}>Turn off</button>
      </div>
    {:else}
      <p>Pick a folder in OneDrive or Google Drive, and your notes stay safe even if this PC breaks.</p>
      <div class="buttons"><button class="soft main" disabled={busy} onclick={choose}>Choose a folder</button></div>
    {/if}
  </div>

  <div class="card box">
    <h3>Restore from a copy</h3>
    {#if picked}
      <p>This copy has {picked.notes} {picked.notes === 1 ? "note" : "notes"} and {pomodoros(picked.pomodoros)}{picked.last_day ? `, up to ${short(picked.last_day)}` : ""}.
        It replaces what is in the app now.</p>
      <div class="buttons">
        <button class="soft" disabled={busy} onclick={() => (picked = null)}>Cancel</button>
        <button class="soft main" disabled={busy} bind:this={yes} onclick={restore}>Restore</button>
      </div>
    {:else}
      <p>New PC? Bring back your notes, history, profiles, scene packs and settings.</p>
      <div class="buttons">
        <button class="soft" disabled={busy} onclick={pick}>Choose a copy</button>
        {#if view.undo}<button class="soft" disabled={busy} onclick={undo}>Undo last restore</button>{/if}
      </div>
    {/if}
  </div>
  <p class={["status", { warn: error }]} role="status">{message}</p>
{/if}

<style>
  .card.box.box { padding: 13px 14px; margin-bottom: 10px; }
  h3 { margin: 0; font-size: 15px; font-weight: 500; }
  p { margin: 6px 0 0; font-size: 13.5px; line-height: 1.4; }
  .place { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--accent); }
  .warn { color: var(--warn); }
  .buttons { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 10px; }
  .soft { height: 30px; padding: 0 13px; border-radius: 15px; background: var(--tint); color: var(--accent); font-size: 14px; }
  .soft.main { background: var(--accent); color: var(--on-accent); }
  .soft:disabled { opacity: 0.6; cursor: default; }
  .status { margin: 0; min-height: 18px; text-align: center; }
</style>
