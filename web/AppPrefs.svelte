<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { alertsPossible } from "./alerts";
  import type { Prefs } from "./backend";

  let prefs = $state<Prefs | null>(null);
  let busy = $state(false);
  let error = $state("");

  // Nothing may come before the call: the phone only asks for permission right after a touch.
  async function save(change: Partial<Prefs>) {
    const saving = invoke<Prefs>("set_prefs", { prefs: change });
    busy = true;
    try {
      prefs = await saving;
      error = "";
    } catch (e) {
      console.error(e);
      prefs = await invoke("prefs");
      error = e === "denied" ? "Alerts are blocked. Allow them in the Settings of your iPhone, under Notifications."
        : "Couldn't turn on the alerts. Check your connection and try again.";
    } finally {
      busy = false;
    }
  }
  onMount(async () => { prefs = await invoke("prefs"); });
</script>

{#if prefs}
  <div class="card">
    <div class="row">
      <label for="volume">Chime</label>
      <div class="sound">
        <input id="volume" type="range" min="0" max="100" step="5" value={prefs.volume} style:--full="{prefs.volume}%"
          oninput={(e) => (prefs!.volume = Number(e.currentTarget.value))} onchange={() => save({ volume: prefs!.volume })} />
        <button onclick={() => invoke("play_chime", { volume: prefs!.volume })} disabled={prefs.volume === 0}>{prefs.volume === 0 ? "Off" : "Try"}</button>
      </div>
    </div>
    {#if alertsPossible}
      <label class="row">
        <span>Alert when time is up</span>
        <input class="switch" type="checkbox" role="switch" checked={prefs.notify} disabled={busy}
          onchange={(e) => save({ notify: e.currentTarget.checked })} />
      </label>
    {/if}
    <label class="row">
      <span>Keep the screen on</span>
      <input class="switch" type="checkbox" role="switch" checked={prefs.awake} disabled={busy}
        onchange={(e) => save({ awake: e.currentTarget.checked })} />
    </label>
  </div>
  <p>{alertsPossible
    ? "The alert also comes with the phone locked. It needs internet when you press Start."
    : "The chime only sounds while the app is open, so keep the screen on during a block."}</p>
  <p>The chime is silent when the phone is.</p>
  <p class="error" role="status">{error}</p>
{/if}

<style>
  .sound { display: flex; align-items: center; gap: 8px; }
  button { min-width: 50px; height: 32px; padding: 0 11px; border-radius: 16px; background: var(--tint); color: var(--accent); font-size: 14px; }
  button:disabled { opacity: 0.6; }
  p { margin: 9px 12px 0; font-size: 13px; line-height: 1.4; }
  .error { color: var(--warn); }
  input[type="range"] { appearance: none; width: 112px; height: 28px; margin: 0; background: none; }
  input[type="range"]::-webkit-slider-runnable-track { height: 8px; border-radius: 4px; background: linear-gradient(to right, var(--accent) var(--full), var(--tint) var(--full)); }
  input[type="range"]::-webkit-slider-thumb { appearance: none; width: 24px; height: 24px; margin-top: -8px; border-radius: 50%; background: var(--paper); border: 3px solid var(--accent); }
</style>
