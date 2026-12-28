<script lang="ts">
  import { devicePixelRatio } from "svelte/reactivity/window";

  /** The first moment of a picture that moves, filling the space like "object-fit: cover". */
  let { src, alt }: { src: string; alt: string } = $props();
  let canvas = $state<HTMLCanvasElement>();
  let width = $state(0);
  let height = $state(0);

  $effect(() => {
    const el = canvas;
    const scale = devicePixelRatio.current ?? 1;
    const w = Math.round(width * scale), h = Math.round(height * scale);
    if (!el || !w || !h) return;
    let gone = false;
    const image = new Image();
    image.src = src;
    image.decode().then(() => {
      if (gone) return;
      el.width = w;
      el.height = h;
      const iw = image.naturalWidth || w, ih = image.naturalHeight || h;
      const zoom = Math.max(w / iw, h / ih);
      const ctx = el.getContext("2d")!;
      ctx.imageSmoothingQuality = "high";
      ctx.drawImage(image, (w - iw * zoom) / 2, (h - ih * zoom) / 2, iw * zoom, ih * zoom);
    }).catch((e) => console.error("still", e));
    return () => { gone = true; };
  });
</script>

<div role="img" aria-label={alt} bind:clientWidth={width} bind:clientHeight={height}><canvas bind:this={canvas}></canvas></div>

<style>
  div { width: 100%; height: 100%; }
  canvas { display: block; width: 100%; height: 100%; }
</style>
