<script lang="ts">
  import Still from "./Still.svelte";
  import type { Scene } from "./scenes";

  let { scene, lively, still = false, night = false, crop = false }:
    { scene: Scene; lively: boolean; /** Pictures that move by themselves stay still. */ still?: boolean; night?: boolean; crop?: boolean; sharpest?: number } = $props();
</script>

<div class={["frame", { night, crop, calm: !lively }]}>
  {#if still}<Still src={scene.src} alt={scene.name ?? ""} />
  {:else}<img src={scene.src} alt={scene.name ?? ""} draggable="false" />{/if}
  {#if night}<div class="lamp" aria-hidden="true"></div>{/if}
</div>

<style>
  .frame { position: relative; width: 100%; height: 100%; overflow: hidden; background: var(--tint); }
  img { display: block; width: 100%; height: 100%; object-fit: cover; object-position: center; }
  /* Subtle cozy breathing motion for still images when lively, disabled in calm mode. */
  .frame:not(.calm) img { animation: gentle 9s ease-in-out infinite; }
  .frame.crop img { animation: none; }
  .lamp {
    position: absolute; inset: 0; pointer-events: none;
    background: radial-gradient(circle at 50% 45%, #ffe9cf 0%, #d3b3ae 45%, #5d5f9c 100%);
    mix-blend-mode: multiply;
  }
  @keyframes gentle {
    0%, 100% { transform: scale(1); }
    50% { transform: scale(1.022); }
  }
  @media (prefers-reduced-motion: reduce) {
    .frame:not(.calm) img { animation: none; }
  }
</style>
