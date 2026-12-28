<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import type { Found } from "./update";

  let { found, close }: { found: Found; close: () => void } = $props();
  let step = $state<"ask" | "working" | "failed">("ask");
  let percent = $state(0);
  let main = $state<HTMLButtonElement>();

  onMount(() => {
    main?.focus();
    const stop = listen<number>("update-progress", (e) => (percent = e.payload));
    return () => { stop.then((f) => f()); };
  });
  function install() {
    step = "working";
    percent = 0;
    invoke("install_update").catch((e) => { step = "failed"; console.error("update", e); });
  }
</script>

<svelte:window onkeydown={(e) => { if (e.key === "Escape" && step !== "working") close(); }} />

<div class="veil">
  <div class="box" role="dialog" aria-labelledby="new">
    <h2 id="new">A new version is here</h2>
    <p class="notes">{found.notes || "Small fixes and improvements."}</p>
    {#if step === "working"}
      <div class="bar" role="progressbar" aria-valuenow={percent} aria-valuemin="0" aria-valuemax="100"><span style:width="{percent}%"></span></div>
      <p role="status">{percent < 100 ? `Downloading, ${percent}%` : "Almost there. The app will open again by itself."}</p>
    {:else}
      <p role="status">{step === "failed" ? "It didn't work this time. Nothing has changed, you can try again." : "It takes a moment. Your notes and history stay."}</p>
      <div class="buttons">
        <button onclick={close}>Later</button>
        <button class="go" bind:this={main} onclick={install}>{step === "failed" ? "Try again" : "Update"}</button>
      </div>
    {/if}
  </div>
</div>

<style>
  .veil { position: absolute; inset: 0; z-index: 6; display: grid; place-items: center; padding: 22px; background: color-mix(in srgb, var(--tint) 72%, transparent); }
  .box { width: 100%; padding: 19px 20px 17px; border-radius: 26px; background: var(--paper); box-shadow: 0 6px 20px rgb(70 50 92 / 0.28); }
  h2 { margin: 0 0 8px; font-size: 19px; font-weight: 600; color: var(--accent); }
  p { margin: 0; font-size: 13.5px; line-height: 1.4; }
  .notes { max-height: 170px; margin-bottom: 14px; overflow-y: auto; scrollbar-width: thin; white-space: pre-wrap; overflow-wrap: anywhere; font-size: 15px; }
  .bar { height: 10px; margin-bottom: 8px; border-radius: 5px; overflow: hidden; background: var(--tint); }
  .bar span { display: block; height: 100%; border-radius: 5px; background: var(--accent); transition: width 0.2s; }
  .buttons { display: flex; justify-content: flex-end; gap: 8px; margin-top: 14px; }
  button { height: 36px; padding: 0 18px; border-radius: 18px; font-size: 15px; }
  button:hover { background: var(--tint); }
  .go { background: var(--accent); color: var(--on-accent); }
  .go:hover { background: var(--accent); filter: brightness(1.1); }
</style>
