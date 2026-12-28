<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import Flower from "./Flower.svelte";
  import { addMonths, firstWeekday, format, localToday, longDay, monthGrid, pomodoros, type Month } from "./journal";

  let { month = $bindable(), open, completed }: { month: string; open: (day: string) => void; completed: number } = $props();

  const first = firstWeekday();
  const week = Array.from({ length: 7 }, (_, i) => ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][(first + i) % 7]);
  let data = $state<Month>({ today: localToday(), days: [] });
  let error = $state(false);
  const byDay = $derived(new Map(data.days.map((d) => [d.day, d])));
  const total = $derived(data.days.reduce((sum, d) => sum + d.count, 0));

  $effect(() => {
    void completed;
    const wanted = month;
    invoke<Month>("journal_month", { month: wanted })
      .then((m) => { if (wanted === month) { data = m; error = false; } })
      .catch((e) => { error = true; console.error(e); });
  });

  function describe(day: string) {
    const d = byDay.get(day);
    return [longDay(day), day === data.today && "today", d?.count && pomodoros(d.count), d?.note && "has a note"].filter(Boolean).join(", ");
  }
</script>

<div class="month">
  <button aria-label="Previous month" onclick={() => (month = addMonths(month, -1))}>
    <svg viewBox="0 0 24 24" width="16" height="16"><path d="M15 5l-7 7 7 7" /></svg>
  </button>
  <h2 aria-live="polite">{format(`${month}-01`, { month: "long", year: "numeric" })}</h2>
  <button aria-label="Next month" disabled={month >= data.today.slice(0, 7)} onclick={() => (month = addMonths(month, 1))}>
    <svg viewBox="0 0 24 24" width="16" height="16"><path d="M9 5l7 7-7 7" /></svg>
  </button>
</div>

<div class="card grid">
  {#each week as name}<span class="name" aria-hidden="true">{name}</span>{/each}
  {#each monthGrid(month, first) as day}
    {#if day}
      {const d = $derived(byDay.get(day))}
      <button class={["day", { today: day === data.today }]} aria-label={describe(day)} title={describe(day)}
        disabled={day > data.today} onclick={() => open(day)}>
        <span>{Number(day.slice(8))}</span>
        <span class="marks">
          {#if d?.count}<Flower size={13} />{#if d.count > 1}<small>{d.count}</small>{/if}{/if}
          {#if d?.note}<svg class="pen" viewBox="0 0 24 24" width="11" height="11"><path d="M4 20l1.2-4.8L16.5 4 20 7.5 8.8 18.8z" /></svg>{/if}
        </span>
      </button>
    {:else}
      <span></span>
    {/if}
  {/each}
</div>
<p>{error ? "Couldn't open the calendar. Please try again." : total ? `${pomodoros(total)} this month` : "Nothing here yet."}</p>

<style>
  .month { display: flex; align-items: center; justify-content: space-between; margin-bottom: 8px; }
  .month button { width: 30px; height: 30px; border-radius: 50%; display: grid; place-items: center; color: var(--accent); }
  .month button:hover:not(:disabled) { background: var(--paper); }
  .month button:disabled { opacity: 0.25; cursor: default; }
  h2 { margin: 0; font-size: 17px; font-weight: 600; }
  .grid { display: grid; grid-template-columns: repeat(7, 1fr); row-gap: 2px; padding: 9px 8px 8px; }
  .name { text-align: center; font-size: 12px; padding-bottom: 4px; }
  .day { height: 42px; border-radius: 13px; display: flex; flex-direction: column; align-items: center; justify-content: flex-start; padding-top: 4px; font-size: 14px; line-height: 17px; }
  .day:hover:not(:disabled) { background: var(--tint); }
  .day:disabled { opacity: 0.35; cursor: default; }
  .today { box-shadow: inset 0 0 0 2px var(--accent); color: var(--accent); }
  .marks { display: flex; align-items: center; height: 14px; gap: 1px; margin-top: 1px; }
  small { font-size: 11px; line-height: 14px; color: var(--ink); }
  .pen { color: var(--accent); stroke-width: 3; margin-left: 1px; }
  p { margin: auto 0; text-align: center; font-size: 13.5px; }
</style>
