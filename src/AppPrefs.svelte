<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { getVersion } from "@tauri-apps/api/app";
  import { invoke } from "@tauri-apps/api/core";

  type Prefs = { volume: number; notify: boolean; autostart: boolean; toggle_key: string; mini_key: string };
  type KeyField = "toggle_key" | "mini_key";

  let prefs = $state<(Prefs & { taken: string[] }) | null>(null);
  let recording = $state<KeyField | null>(null);
  let hint = $state("");
  let error = $state("");

  const keys: { field: KeyField; action: string; label: string }[] = [
    { field: "toggle_key", action: "toggle", label: "Start or pause" },
    { field: "mini_key", action: "mini", label: "Mini window" },
  ];

  async function save(change: Partial<Prefs> = {}) {
    const { taken: _, ...now } = $state.snapshot(prefs!);
    try {
      prefs = await invoke("set_prefs", { prefs: { ...now, ...change } });
      error = "";
    } catch (e) {
      prefs = await invoke("prefs");
      error = "Couldn't save that. Please try again.";
      console.error(e);
    }
  }

  function record(field: KeyField) {
    if (recording === field) return stop();
    recording = field;
    hint = "";
    invoke("free_shortcuts");
  }
  /** Puts the saved shortcuts back to work. */
  function stop() {
    if (!recording) return;
    recording = null;
    hint = "";
    save();
  }
  onDestroy(stop);

  function pressed(e: KeyboardEvent) {
    if (!recording) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.key === "Escape") return stop();
    if (["Control", "Alt", "Shift", "Meta", "AltGraph"].includes(e.key)) return;
    const alone = /^F([1-9]|1[0-9]|2[0-4])$/.test(e.code);
    if (e.metaKey || (!alone && !e.ctrlKey && !e.altKey)) { hint = "Use Ctrl or Alt with another key."; return; }
    const parts = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.code.replace(/^(Key|Digit)/, "")];
    const field = recording;
    recording = null;
    save({ [field]: parts.filter(Boolean).join("+") });
  }

  onMount(async () => { prefs = await invoke("prefs"); });
</script>

<svelte:window onkeydowncapture={pressed} />

{#if prefs}
  <div class="card">
    <div class="row">
      <label for="volume">Chime</label>
      <div class="sound">
        <input id="volume" type="range" min="0" max="100" step="5" value={prefs.volume}
          style:--full="{prefs.volume}%"
          oninput={(e) => (prefs!.volume = Number(e.currentTarget.value))} onchange={() => save()} />
        <button class="soft" onclick={() => invoke("play_chime", { volume: prefs!.volume })} disabled={prefs.volume === 0}>
          {prefs.volume === 0 ? "Off" : "Try"}
        </button>
      </div>
    </div>
    <label class="row">
      <span>Notifications</span>
      <input class="switch" type="checkbox" role="switch" checked={prefs.notify}
        onchange={(e) => save({ notify: e.currentTarget.checked })} />
    </label>
    <label class="row">
      <span>Start with Windows</span>
      <input class="switch" type="checkbox" role="switch" checked={prefs.autostart}
        onchange={(e) => save({ autostart: e.currentTarget.checked })} />
    </label>
  </div>

  <h3>Shortcuts</h3>
  <div class="card">
    {#each keys as k}
      <div class="row">
        <span id={k.field}>{k.label}</span>
        <div class="key">
          <button class={["soft", { on: recording === k.field }]} aria-describedby={k.field} onclick={() => record(k.field)}>
            {recording === k.field ? "Press keys…" : prefs[k.field] || "None"}
          </button>
          <button class="clear" aria-label="Remove shortcut: {k.label}" title="Remove"
            disabled={!prefs[k.field]} onclick={() => { recording = null; save({ [k.field]: "" }); }}>
            <svg viewBox="0 0 24 24" width="13" height="13"><path d="m7 7 10 10M17 7 7 17" /></svg>
          </button>
        </div>
      </div>
      {#if prefs.taken.includes(k.action) && !recording}
        <p class="taken">{prefs[k.field]} is already in use. Try another one.</p>
      {/if}
    {/each}
  </div>
  <p role="status">{error || hint}</p>
  <footer>{#await getVersion() then version}Version {version}{/await}</footer>
{/if}

<style>
  h3 { font-size: 14px; font-weight: 500; margin: 11px 14px 5px; }
  .sound, .key { display: flex; align-items: center; gap: 8px; }
  .soft { min-width: 50px; height: 30px; padding: 0 11px; border-radius: 15px; background: var(--tint); color: var(--accent); font-size: 14px; }
  .soft.on { background: var(--accent); color: var(--on-accent); }
  .soft:disabled { opacity: 0.6; cursor: default; }
  .clear { width: 24px; height: 24px; border-radius: 50%; display: grid; place-items: center; color: var(--accent); }
  .clear:hover:not(:disabled) { background: var(--tint); }
  .clear:disabled { opacity: 0.25; cursor: default; }
  footer { margin-top: auto; text-align: center; font-size: 13px; }
  .taken { margin: -5px 0 8px; font-size: 13px; color: var(--warn); }
  p[role="status"] { margin: 8px 0 0; min-height: 18px; text-align: center; font-size: 13.5px; }

  input[type="range"] { appearance: none; width: 112px; height: 22px; margin: 0; background: none; cursor: pointer; }
  input[type="range"]::-webkit-slider-runnable-track { height: 8px; border-radius: 4px; background: linear-gradient(to right, var(--accent) var(--full), var(--tint) var(--full)); }
  input[type="range"]::-webkit-slider-thumb { appearance: none; width: 20px; height: 20px; margin-top: -6px; border-radius: 50%; background: var(--paper); border: 3px solid var(--accent); }
  input:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
</style>
