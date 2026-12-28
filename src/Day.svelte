<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import Flower from "./Flower.svelte";
  import NoteEditor from "./NoteEditor.svelte";
  import { addDays, duration, localToday, longDay, pomodoros, type DayPage } from "./journal";

  let { day, open, completed }: { day: string; open: (day: string) => void; completed: number } = $props();

  let page = $state<DayPage | null>(null);
  let error = $state(false);
  let editing = $state(false);
  let saves = $state(0);
  const today = $derived(page?.today ?? localToday());

  onMount(() => {
    const stop = listen("note-saved", () => saves++);
    return () => { stop.then((f) => f()); };
  });
  $effect(() => { void day; editing = false; });
  // Follows the pomodoros that finish and what is written in the note of today.
  $effect(() => {
    void completed; void saves;
    const wanted = day;
    invoke<DayPage>("journal_day", { day: wanted })
      .then((p) => { if (wanted === day) { page = p; error = false; } })
      .catch((e) => { error = true; console.error(e); });
  });

  const time = (unix: number) => new Date(unix * 1000).toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" });
</script>

<div class="title">
  <button aria-label="Previous day" onclick={() => open(addDays(day, -1))}>
    <svg viewBox="0 0 24 24" width="16" height="16"><path d="M15 5l-7 7 7 7" /></svg>
  </button>
  <h2 aria-live="polite">{day === today ? "Today" : longDay(day)}</h2>
  <button aria-label="Next day" disabled={day >= today} onclick={() => open(addDays(day, 1))}>
    <svg viewBox="0 0 24 24" width="16" height="16"><path d="M9 5l7 7-7 7" /></svg>
  </button>
</div>

{#if page?.day === day}
  <div class="card done">
    {#if page.blocks.length}
      <strong>{pomodoros(page.blocks.length)}, {duration(page.minutes)}</strong>
      <ul>
        {#each page.blocks as b}<li title={duration(b.minutes)}><Flower size={15} />{time(b.started)}</li>{/each}
      </ul>
    {:else}
      <span class="none">{day === today ? "No pomodoros yet today." : "A day without pomodoros."}</span>
    {/if}
  </div>
  {#if editing}
    <div class="edit"><NoteEditor {day} placeholder="What did you work on?" focus /></div>
  {:else}
    <div class={["read", { empty: !page.note }]}>{page.note || (day === today ? "Your note for today will show up here." : "No note for this day.")}</div>
  {/if}
  <button class="change" onclick={() => day === today ? invoke("open_note") : (editing = !editing)}>
    {#if !editing}<svg viewBox="0 0 24 24" width="13" height="13"><path d="M4 20l1.2-4.8L16.5 4 20 7.5 8.8 18.8z" /></svg>{/if}
    {day === today ? "Write a note" : editing ? "Done" : page.note ? "Edit" : "Add a note"}
  </button>
{/if}
{#if error}<p role="status">Couldn't open this day. Please try again.</p>{/if}

<style>
  .title { display: flex; align-items: center; justify-content: space-between; margin-bottom: 8px; }
  .title button { width: 30px; height: 30px; border-radius: 50%; display: grid; place-items: center; color: var(--accent); }
  .title button:hover:not(:disabled) { background: var(--paper); }
  .title button:disabled { opacity: 0.25; cursor: default; }
  h2 { margin: 0; font-size: 17px; font-weight: 600; }
  .done { padding: 11px 14px; font-size: 14px; }
  strong { font-weight: 600; font-size: 15px; }
  ul { list-style: none; margin: 7px 0 0; padding: 0; display: flex; flex-wrap: wrap; gap: 5px 12px; max-height: 64px; overflow-y: auto; scrollbar-width: thin; }
  li { display: flex; align-items: center; gap: 4px; font-size: 13px; min-width: 76px; }
  .edit { flex: 1; min-height: 0; margin-top: 10px; display: flex; flex-direction: column; }
  .read { flex: 1; min-height: 0; margin: 10px 0; padding: 13px 15px; border-radius: 22px; background: var(--paper); font-size: 15px; line-height: 1.45;
    white-space: pre-wrap; overflow-wrap: anywhere; overflow-y: auto; scrollbar-width: thin; user-select: text; }
  .empty { color: color-mix(in srgb, var(--ink) 78%, var(--paper)); }
  .change { align-self: center; flex: none; display: flex; align-items: center; gap: 5px; height: 30px; padding: 0 15px; border-radius: 15px; font-size: 14px; background: var(--accent); color: var(--on-accent); }
  p { margin: 6px 0 0; text-align: center; font-size: 13px; }
</style>
