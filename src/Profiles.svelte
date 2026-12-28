<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";

  type Profile = { id: number; name: string; focus: number; short: number; long: number; every: number };
  type Settings = { profiles: Profile[]; active: number };
  type Field = "focus" | "short" | "long" | "every";

  let { waiting }: { waiting: boolean } = $props();

  let data = $state<Settings>({ profiles: [], active: 0 });
  let error = $state("");
  /** Profile waiting for a second click before it is deleted. */
  let deleting = $state(0);
  const profile = $derived(data.profiles.find((p) => p.id === data.active));

  const rows: { key: Field; label: string; unit: string; min: number; max: number; step: number }[] = [
    { key: "focus", label: "Focus", unit: "min", min: 1, max: 180, step: 5 },
    { key: "short", label: "Short break", unit: "min", min: 1, max: 60, step: 1 },
    { key: "long", label: "Long break", unit: "min", min: 1, max: 120, step: 5 },
    { key: "every", label: "Long break after", unit: "", min: 2, max: 8, step: 1 },
  ];

  async function call(command: string, args?: Record<string, unknown>) {
    deleting = 0;
    try {
      data = await invoke<Settings>(command, args);
      error = "";
    } catch (e) {
      error = "Couldn't save that. Please try again.";
      console.error(e);
    }
  }
  const save = (change: Partial<Profile>) => call("save_profile", { profile: { ...$state.snapshot(profile), ...change } });
  const add = () => call("save_profile", { profile: { id: 0, name: "New", focus: 25, short: 5, long: 15, every: 4 } });

  /** Moves to the next or previous multiple of the step. */
  function nudge(row: (typeof rows)[number], direction: 1 | -1) {
    const now = profile![row.key];
    const next = direction === 1
      ? Math.floor(now / row.step) * row.step + row.step
      : Math.ceil(now / row.step) * row.step - row.step;
    save({ [row.key]: Math.min(row.max, Math.max(row.min, next)) });
  }
  function typed(row: (typeof rows)[number], input: HTMLInputElement) {
    const value = Math.round(Number(input.value));
    if (input.value.trim() === "" || !Number.isFinite(value)) { input.value = String(profile![row.key]); return; }
    const kept = Math.min(row.max, Math.max(row.min, value));
    input.value = String(kept);
    save({ [row.key]: kept });
  }

  onMount(() => { call("settings"); });
</script>

<div class="profiles" role="group" aria-label="Profiles">
  {#each data.profiles as p (p.id)}
    <button class={["chip", { on: p.id === data.active }]} aria-pressed={p.id === data.active}
      onclick={() => call("select_profile", { id: p.id })}>{p.name}</button>
  {/each}
  <button class="chip add" onclick={add}>+ New</button>
</div>

{#if profile}
  {#key profile.id}
    <div class="card">
      <label class="row">
        <span>Name</span>
        <input class="name" type="text" maxlength="20" spellcheck="false" value={profile.name}
          onchange={(e) => save({ name: e.currentTarget.value })} />
      </label>
      {#each rows as row}
        <div class="row">
          <label for={row.key}>{row.label}</label>
          <div class="stepper">
            <button aria-label="Less: {row.label}" disabled={profile[row.key] <= row.min} onclick={() => nudge(row, -1)}>
              <svg viewBox="0 0 24 24" width="14" height="14"><path d="M5 12h14" /></svg>
            </button>
            <input id={row.key} type="text" inputmode="numeric" maxlength="3" value={profile[row.key]}
              onchange={(e) => typed(row, e.currentTarget)} />
            <button aria-label="More: {row.label}" disabled={profile[row.key] >= row.max} onclick={() => nudge(row, 1)}>
              <svg viewBox="0 0 24 24" width="14" height="14"><path d="M5 12h14M12 5v14" /></svg>
            </button>
            <small>{row.unit}</small>
          </div>
        </div>
      {/each}
    </div>
  {/key}
  <p role="status">{error || (waiting ? "Changes start with the next block." : "")}</p>
  {#if data.profiles.length > 1}
    <button class="delete" onblur={() => (deleting = 0)}
      onclick={() => deleting === profile.id ? call("delete_profile", { id: profile.id }) : (deleting = profile.id)}>
      {deleting === profile.id ? "Click again to delete it" : `Delete "${profile.name}"`}
    </button>
  {/if}
{/if}

<style>
  .profiles { display: flex; flex-wrap: wrap; gap: 6px; margin: 0 0 10px; max-height: 70px; overflow-y: auto; scrollbar-width: thin; flex: none; padding: 1px; }
  .chip { height: 31px; padding: 0 13px; border-radius: 16px; background: var(--paper); font-size: 14px; }
  .chip.on { background: var(--accent); color: var(--on-accent); }
  .chip.add { background: none; color: var(--accent); }
  input { font: inherit; color: inherit; border: 0; background: var(--tint); border-radius: 11px; height: 30px; user-select: text; }
  input:focus { outline: 2px solid var(--accent); }
  .name { width: 158px; padding: 0 10px; }
  .stepper { display: flex; align-items: center; gap: 5px; }
  .stepper input { width: 42px; text-align: center; padding: 0; font-weight: 600; }
  .stepper button { width: 28px; height: 28px; border-radius: 50%; display: grid; place-items: center; color: var(--accent); }
  .stepper button:hover:not(:disabled) { background: var(--tint); }
  .stepper button:disabled { opacity: 0.3; cursor: default; }
  small { width: 25px; font-size: 13px; }
  p { margin: 9px 0 0; min-height: 18px; text-align: center; font-size: 13.5px; }
  .delete { align-self: center; margin-top: auto; padding: 5px 14px; border-radius: 14px; font-size: 14px; color: var(--accent); }
  .delete:hover { background: var(--paper); }
</style>
