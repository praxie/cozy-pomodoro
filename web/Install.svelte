<script lang="ts">
  import { look, skin } from "../src/look.svelte";
  import Scene from "../src/Scene.svelte";
  import { scenes } from "../src/scenes";
</script>

<!-- In Safari the notes would be kept apart from those of the installed app, so the app only runs installed. -->
<main class="skin" style={skin(scenes[0], look.night)}>
  <div class="picture"><div class="layer"><Scene scene={scenes[0]} night={look.night} still={look.calm} lively={!look.calm} sharpest={1.5} /></div></div>
  <section>
    <h1>Cozy Pomodoro</h1>
    <p>Add it to your Home Screen to use it like any other app.</p>
    <ol>
      <li><span>Tap <b>Share</b> <svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true"><path d="M12 15V3M8 7l4-4 4 4M7 11H5v10h14V11h-2" /></svg>
        in Safari. If you don't see it, tap <b>⋯</b> first.</span></li>
      <li><span>Choose <b>Add to Home Screen</b> and then <b>Add</b>.</span></li>
      <li><span>Open it from its new icon.</span></li>
    </ol>
  </section>
</main>

<style>
  main { position: fixed; inset: 0; overflow-y: auto; display: flex; flex-direction: column; }
  .picture { position: relative; flex: none; height: 44%; overflow: hidden; }
  .layer { position: absolute; top: 0; left: 50%; height: 100%; min-width: 100%; aspect-ratio: 9 / 8; transform: translateX(-50%); }
  section { padding: 24px 26px calc(env(safe-area-inset-bottom) + 20px); font-size: 17px; line-height: 1.4; }
  h1 { margin: 0; font-size: 27px; font-weight: 600; color: var(--accent); }
  p { margin: 6px 0 18px; }
  ol { margin: 0; padding: 0; list-style: none; counter-reset: step; display: grid; gap: 14px; }
  li { display: flex; gap: 12px; counter-increment: step; }
  li::before { content: counter(step); flex: none; width: 30px; height: 30px; border-radius: 50%; display: grid; place-items: center; background: var(--accent); color: var(--on-accent); }
  b { font-weight: 600; }
  svg { display: inline; vertical-align: -4px; color: var(--accent); }
</style>
