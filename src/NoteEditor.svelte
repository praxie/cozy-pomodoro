<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { longDay, type DayPage } from "./journal";

  let { day, placeholder, focus = false }: { day: string; placeholder: string; focus?: boolean } = $props();

  let area: HTMLTextAreaElement;
  let note = $state("");
  let status = $state("");
  /** What is written but not saved yet, with the day it belongs to. */
  let unsaved: { day: string; text: string } | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;

  export function save(): Promise<void> {
    clearTimeout(timer);
    if (!unsaved) return Promise.resolve();
    const writing = unsaved;
    unsaved = null;
    return invoke("save_note", writing).then(
      () => { if (writing.day === day && !unsaved) status = "Saved"; },
      (e) => { unsaved ??= writing; status = "Couldn't save your note. Keep this open and try again."; console.error(e); },
    );
  }
  function typed(text: string) {
    note = text;
    unsaved = { day, text };
    status = "";
    clearTimeout(timer);
    timer = setTimeout(save, 400);
  }

  $effect(() => {
    const wanted = day;
    status = "";
    invoke<DayPage>("journal_day", { day: wanted })
      .then((p) => { if (wanted === day) note = unsaved?.day === wanted ? unsaved.text : p.note; })
      .catch((e) => { status = "Couldn't open this note. Please try again."; console.error(e); });
    // Leaving never loses what was written.
    return () => { void save(); };
  });
  onMount(() => { if (focus) area.focus(); });
</script>

<textarea bind:this={area} maxlength="2000" spellcheck="false" aria-label="Note for {longDay(day)}" {placeholder}
  value={note} oninput={(e) => typed(e.currentTarget.value)} onblur={() => save()}></textarea>
<p role="status">{status}</p>

<style>
  textarea { flex: 1; min-height: 0; padding: 13px 15px; border: 0; border-radius: 22px; resize: none; user-select: text;
    background: var(--paper); color: inherit; font: inherit; font-size: 15px; line-height: 1.45; scrollbar-width: thin; }
  textarea::placeholder { color: var(--ink); opacity: 0.65; }
  textarea:focus { outline: 2px solid var(--accent); outline-offset: -2px; }
  p { margin: 5px 0 0; min-height: 17px; text-align: center; font-size: 13px; }
</style>
