<script lang="ts">
  let { size = 17, bloom = true, pop = false }: { size?: number; bloom?: boolean; pop?: boolean } = $props();
</script>

<svg viewBox="-12 -12 24 24" width={size} height={size} class={{ bloom, pop: pop && bloom }} aria-hidden="true">
  {#each { length: 5 } as _, p}<ellipse cy="-6" rx="4" ry="5.4" transform="rotate({p * 72})" />{/each}
  <circle r="2.8" />
</svg>

<style>
  ellipse { fill: var(--ink); fill-opacity: 0.16; stroke: none; }
  circle { fill: var(--tint); stroke: none; }
  .bloom ellipse { fill: #5b8fe0; fill-opacity: 1; }
  .bloom circle { fill: #ffe28a; }
  .pop { animation: pop 0.6s ease-out; }
  @keyframes pop { from { transform: scale(0.3) rotate(-70deg); } 60% { transform: scale(1.25) rotate(8deg); } }
</style>
