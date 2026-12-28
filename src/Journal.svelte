<script lang="ts">
  import Calendar from "./Calendar.svelte";
  import Day from "./Day.svelte";
  import Sheet from "./Sheet.svelte";
  import Stats from "./Stats.svelte";
  import { localToday } from "./journal";

  let { completed, close }: { completed: number; close: () => void } = $props();

  let tab = $state<"calendar" | "stats">("calendar");
  let day = $state<string | null>(null);
  let month = $state(localToday().slice(0, 7));

  function open(d: string) {
    day = d;
    month = d.slice(0, 7);
    tab = "calendar";
  }
</script>

<Sheet label="Journal" tabs={{ calendar: "Calendar", stats: "Stats" }} bind:tab
  close={() => { if (tab === "calendar" && day) day = null; else close(); }}>
  {#if tab === "stats"}
    <Stats {open} {completed} />
  {:else if day}
    <Day {day} {open} {completed} />
  {:else}
    <Calendar bind:month {open} {completed} />
  {/if}
</Sheet>
