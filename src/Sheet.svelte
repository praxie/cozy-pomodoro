<script lang="ts" generics="T extends string">
  import { onMount, type Snippet } from "svelte";

  let { label, tabs, tab = $bindable(), close, children }:
    { label: string; tabs: Record<T, string>; tab: T; close: () => void; children: Snippet } = $props();
  let back: HTMLButtonElement;
  onMount(() => back.focus());
</script>

<svelte:window onkeydown={(e) => { if (e.key === "Escape") close(); }} />

<div class="sheet" role="dialog" aria-label={label}>
  <header data-tauri-drag-region>
    <button class="round" aria-label="Back" title="Back" bind:this={back} onclick={close}>
      <svg viewBox="0 0 24 24" width="18" height="18"><path d="M15 5l-7 7 7 7" /></svg>
    </button>
    <div class={["tabs", { many: Object.keys(tabs).length > 3 }]} role="tablist" aria-label={label}>
      {#each Object.entries(tabs) as [id, name]}
        <button role="tab" aria-selected={tab === id} onclick={() => (tab = id as T)}>{name}</button>
      {/each}
    </div>
  </header>
  {@render children()}
</div>

<style>
  .sheet { position: absolute; inset: 0; z-index: 5; display: flex; flex-direction: column; padding: 14px 16px 12px; background: var(--tint); border-radius: 30px; }
  header { display: flex; align-items: center; gap: 10px; margin-bottom: 12px; }
  .round { flex: none; width: 34px; height: 34px; border-radius: 50%; display: grid; place-items: center; background: var(--paper); color: var(--accent); }
  .tabs { flex: 1; display: flex; justify-content: center; gap: 4px; margin-right: 44px; pointer-events: none; }
  /* No room left to centre them in the window. */
  .tabs.many { gap: 2px; margin-right: 0; }
  .tabs.many button { padding: 0 12px; }
  .tabs button { pointer-events: auto; height: 34px; padding: 0 14px; border-radius: 17px; font-size: 16px; }
  .tabs [aria-selected="true"] { background: var(--paper); color: var(--accent); }
  .sheet :global(.card) { background: var(--paper); border-radius: 22px; padding: 5px 14px; flex: none; }
  .sheet :global(.row) { display: flex; align-items: center; justify-content: space-between; min-height: 44px; font-size: 15px; }
  .sheet :global(.row + .row) { border-top: 2px solid var(--tint); }
</style>
