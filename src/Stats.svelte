<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { duration, format, longDay, pomodoros, type Stats } from "./journal";

  let { open, completed }: { open: (day: string) => void; completed: number } = $props();

  let data = $state<Stats | null>(null);
  let error = $state(false);
  let pointed = $state<number | null>(null);

  $effect(() => {
    void completed;
    invoke<Stats>("journal_stats").then((s) => { data = s; error = false; }, (e) => { error = true; console.error(e); });
  });

  const PLOT = 116;
  const today = $derived(data?.week[6]);
  const most = $derived(Math.max(1, ...(data?.week.map((d) => d.minutes) ?? [])));
  const total = $derived(data?.week.reduce((sum, d) => sum + d.minutes, 0) ?? 0);
  /** The best day carries its value, so the bars have a scale. */
  const best = $derived(total ? data!.week.findLastIndex((d) => d.minutes === most) : -1);
  const shown = $derived(pointed === null ? null : data?.week[pointed]);
</script>

{#if data && today}
  <div class="tiles">
    <div class="card"><strong>{today.count}</strong><span>{today.count === 1 ? "pomodoro" : "pomodoros"} today</span></div>
    <div class="card"><strong>{duration(today.minutes)}</strong><span>of focus today</span></div>
  </div>
  <div class="card streak">
    <strong>{data.streak} {data.streak === 1 ? "day" : "days"} in a row</strong>
    <span>{data.streak === 0 ? "One pomodoro starts a streak." : today.count ? "Today counts already." : "One pomodoro today keeps it going."}</span>
  </div>
  <div class="card chart">
    <h2>Last 7 days</h2>
    <p>{shown ? `${longDay(shown.day)}: ${shown.minutes ? `${duration(shown.minutes)}, ${pomodoros(shown.count)}` : "no pomodoros"}`
      : total ? `${duration(total)} of focus` : "Your first bar is waiting."}</p>
    <div class="bars" role="group" aria-label="Focus time, last 7 days">
      {#each data.week as d, i}
        <button aria-label="{longDay(d.day)}: {duration(d.minutes)}, {pomodoros(d.count)}" onclick={() => open(d.day)}
          onpointerenter={() => (pointed = i)} onpointerleave={() => (pointed = null)}
          onfocus={() => (pointed = i)} onblur={() => (pointed = null)}>
          <span class="plot" style:height="{PLOT}px">
            {#if i === best}<small>{duration(d.minutes)}</small>{/if}
            <span class={["bar", { dim: pointed !== null && pointed !== i }]}
              style:height="{d.minutes ? Math.max(4, d.minutes / most * (PLOT - 20)) : 0}px"></span>
          </span>
          <span class={["name", { now: i === 6 }]}>{i === 6 ? "Today" : format(d.day, { weekday: "short" })}</span>
        </button>
      {/each}
    </div>
  </div>
{:else if error}
  <p class="error">Couldn't open your stats. Please try again.</p>
{/if}

<style>
  .tiles { display: grid; grid-template-columns: 1fr 1fr; gap: 9px; margin-bottom: 9px; }
  .tiles .card, .streak { display: flex; flex-direction: column; padding: 10px 15px; }
  strong { font-weight: 600; font-size: 21px; line-height: 1.2; }
  .streak strong { font-size: 17px; }
  .card span { font-size: 13.5px; }
  .chart { margin-top: 9px; padding: 11px 13px 7px; }
  h2 { margin: 0 2px; font-size: 15px; font-weight: 600; }
  p { margin: 1px 2px 0; font-size: 13px; line-height: 17px; white-space: nowrap; }
  .error { white-space: normal; text-align: center; margin-top: 40px; }
  .bars { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); margin-top: 5px; }
  .bars button { display: flex; flex-direction: column; align-items: center; border-radius: 9px; }
  /* The ring goes on the day name, where it does not cross the numbers. */
  .bars button:focus-visible { outline: none; }
  .bars button:focus-visible .name { outline: 2px solid var(--accent); outline-offset: -1px; border-radius: 7px; padding: 0 5px; }
  .plot { width: 100%; display: flex; flex-direction: column; align-items: center; justify-content: flex-end; border-bottom: 2px solid var(--tint); }
  .bar { width: 22px; border-radius: 4px 4px 0 0; background: var(--accent); transition: opacity 0.15s; }
  .bar.dim { opacity: 0.45; }
  small { font-size: 12px; line-height: 18px; white-space: nowrap; }
  .card .name { font-size: 12px; line-height: 21px; }
  .now { font-weight: 600; }
</style>
