<script lang="ts" module>
  export type MenuItem = { label: string; run: () => unknown } | "line";
</script>

<script lang="ts">
  import { onMount } from "svelte";

  let { x, y, items, close }: { x: number; y: number; items: MenuItem[]; close: () => void } = $props();
  let menu: HTMLDivElement;
  let place = $state({ left: 0, top: 0 });

  // Keep the whole menu inside the window, away from the rounded corners.
  $effect(() => {
    const gap = 10;
    place = {
      left: Math.max(gap, Math.min(x, innerWidth - menu.offsetWidth - gap)),
      top: Math.max(gap, Math.min(y, innerHeight - menu.offsetHeight - gap)),
    };
  });

  onMount(() => {
    const before = document.activeElement as HTMLElement | null;
    menu.focus();
    return () => before?.focus?.();
  });

  function keys(e: KeyboardEvent) {
    if (e.key === "Escape" || e.key === "Tab") { e.preventDefault(); return close(); }
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    e.preventDefault();
    const all = [...menu.querySelectorAll("button")];
    const at = all.indexOf(document.activeElement as HTMLButtonElement);
    const next = e.key === "ArrowDown" ? at + 1 : at < 0 ? -1 : at - 1;
    all.at(next % all.length)?.focus();
  }
</script>

<svelte:window onblur={close} onpointerdown={(e) => { if (!menu.contains(e.target as Node)) close(); }} />

<div class="menu" role="menu" tabindex="-1" bind:this={menu} onkeydown={keys}
  style:left="{place.left}px" style:top="{place.top}px">
  {#each items as item}
    {#if item === "line"}
      <hr />
    {:else}
      <button role="menuitem" tabindex="-1" onclick={() => { close(); item.run(); }}>{item.label}</button>
    {/if}
  {/each}
</div>

<style>
  .menu {
    position: fixed; z-index: 10; min-width: 160px; padding: 7px; outline: 0;
    background: var(--paper); border-radius: 20px; box-shadow: 0 6px 20px rgb(70 50 92 / 0.28);
  }
  button { display: block; width: 100%; padding: 6px 13px; border-radius: 13px; text-align: left; font-size: 15px; }
  button:hover, button:focus { background: var(--tint); color: var(--accent); outline: 0; }
  hr { border: 0; border-top: 2px solid var(--tint); margin: 5px 10px; }
</style>
