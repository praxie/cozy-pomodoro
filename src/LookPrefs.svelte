<script lang="ts">
  import { look, setLook } from "./look.svelte";
  import type { Choice } from "./night";
  import {
    createEmptyTheme, deleteCustomTheme, exportThemePackJson, fileToScene,
    importThemePack, saveCustomTheme, selectTheme, themes, type Scene, type ThemePack,
  } from "./themes.svelte";
  import type { Mode } from "./timer.svelte";

  const choices: [Choice, string][] = [["auto", "Auto"], ["day", "Day"], ["night", "Night"]];
  const about = { auto: "Night falls at 7 PM and ends at 7 AM.", day: "Always bright.", night: "Always lamplight." };
  const modes: [Mode, string][] = [["focus", "Study"], ["short", "Short break"], ["long", "Long break"]];

  let error = $state("");
  let notice = $state("");
  let editingId = $state<string | null>(null);
  const editing = $derived(themes.packs.find((p) => p.id === editingId && !p.builtIn) ?? null);

  const save = (change: Parameters<typeof setLook>[0]) =>
    setLook(change).then(() => (error = ""), (e) => { error = "Couldn't save that. Please try again."; console.error(e); });

  async function addPack() {
    error = ""; notice = "";
    const pack = await createEmptyTheme(`Custom ${themes.packs.length}`);
    editingId = pack.id;
  }

  async function renamePack(pack: ThemePack, name: string) {
    await saveCustomTheme({ ...pack, name });
  }

  async function addImage(pack: ThemePack, mode: Mode, input: HTMLInputElement) {
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    error = ""; notice = "";
    try {
      const scene = await fileToScene(file, mode);
      await saveCustomTheme({ ...pack, scenes: [...pack.scenes, scene] });
      notice = "Added scene & matched colours.";
    } catch (e) {
      error = e instanceof Error ? e.message : "Couldn't load that image.";
    }
  }

  async function updateScene(pack: ThemePack, sceneId: string, patch: Partial<Scene>) {
    const scenes = pack.scenes.map((s) => (s.id === sceneId ? { ...s, ...patch } : s));
    await saveCustomTheme({ ...pack, scenes });
  }

  async function removeScene(pack: ThemePack, sceneId: string) {
    await saveCustomTheme({ ...pack, scenes: pack.scenes.filter((s) => s.id !== sceneId) });
  }

  async function exportPack(pack: ThemePack) {
    error = ""; notice = "";
    try {
      const json = exportThemePackJson(pack);
      const slug = pack.name.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "theme";
      const file = new File([json], `${slug}.cozytheme.json`, { type: "application/json" });
      if (navigator.canShare?.({ files: [file] })) {
        try { return await navigator.share({ files: [file] }); }
        catch (e) { if ((e as Error)?.name === "AbortError") return; }
      }
      const link = document.createElement("a");
      link.href = URL.createObjectURL(file);
      link.download = file.name;
      document.body.append(link);
      link.click();
      link.remove();
      setTimeout(() => URL.revokeObjectURL(link.href), 60_000);
      notice = "Theme pack exported.";
    } catch (e) {
      console.error(e);
      error = "Couldn't export that theme pack.";
    }
  }

  async function onImport(input: HTMLInputElement) {
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    error = ""; notice = "";
    try {
      const pack = await importThemePack(await file.text());
      editingId = null;
      notice = `Imported "${pack.name}".`;
    } catch (e) {
      error = e === "newer" ? "That theme pack is from a newer version." : "That file isn't a valid theme pack.";
    }
  }

  async function removePack(id: string) {
    if (editingId === id) editingId = null;
    await deleteCustomTheme(id);
  }
</script>

{#if editing}
  <div class="card box">
    <div class="head">
      <button class="pill" onclick={() => (editingId = null)}>← Back</button>
      <input class="name" aria-label="Theme name" value={editing.name} maxlength="32"
        onchange={(e) => renamePack(editing, e.currentTarget.value)} />
    </div>
    <p class="hint">Add your own GIFs or images for each phase. Empty phases fall back to Cozy Cat.</p>

    {#each modes as [mode, label]}
      <div class="phase">
        <div class="phase-head">
          <h4>{label}</h4>
          <label class="pick">+ Add GIF / image
            <input type="file" accept="image/gif,image/webp,image/png,image/jpeg,image/svg+xml"
              onchange={(e) => addImage(editing, mode, e.currentTarget)} />
          </label>
        </div>
        {#if editing.scenes.filter((s) => s.mode === mode).length === 0}
          <p class="empty">Using Cozy Cat default</p>
        {:else}
          <div class="list">
            {#each editing.scenes.filter((s) => s.mode === mode) as s (s.id)}
              <div class="item">
                <img src={s.src} alt={s.name ?? label} />
                <div class="meta">
                  <div class="colors">
                    <label title="Day background"><input type="color" value={s.tint} onchange={(e) => updateScene(editing, s.id, { tint: e.currentTarget.value })} /><span>Day</span></label>
                    <label title="Day accent"><input type="color" value={s.accent} onchange={(e) => updateScene(editing, s.id, { accent: e.currentTarget.value })} /></label>
                    <label title="Night background"><input type="color" value={s.night.tint} onchange={(e) => updateScene(editing, s.id, { night: { ...s.night, tint: e.currentTarget.value } })} /><span>Night</span></label>
                    <label title="Night accent"><input type="color" value={s.night.accent} onchange={(e) => updateScene(editing, s.id, { night: { ...s.night, accent: e.currentTarget.value } })} /></label>
                  </div>
                  <button class="del" onclick={() => removeScene(editing, s.id)}>Remove</button>
                </div>
              </div>
            {/each}
          </div>
        {/if}
      </div>
    {/each}
  </div>
{:else}
  <div class="card box">
    <h3>Scene pack</h3>
    <div class="packs">
      {#each themes.packs as p (p.id)}
        <div class={["pack", { on: themes.activeId === p.id }]}>
          <button class="use" onclick={() => selectTheme(p.id)}>
            <span class="dot" aria-hidden="true"></span>
            <span>{p.name}</span>
          </button>
          {#if !p.builtIn}
            <div class="acts">
              <button class="mini" onclick={() => { selectTheme(p.id); editingId = p.id; }}>Edit</button>
              <button class="mini" onclick={() => exportPack(p)}>Export</button>
              <button class="mini warn" onclick={() => removePack(p.id)}>Delete</button>
            </div>
          {/if}
        </div>
      {/each}
    </div>
    <div class="bar">
      <button class="pill main" onclick={addPack}>+ New pack</button>
      <label class="pick">Import pack<input type="file" accept=".json,application/json" onchange={(e) => onImport(e.currentTarget)} /></label>
    </div>
  </div>

  <div class="card box">
    <h3 id="look">Day and night</h3>
    <div class="choices" role="group" aria-labelledby="look">
      {#each choices as [id, name]}
        <button class={{ on: look.choice === id }} aria-pressed={look.choice === id} onclick={() => save({ look: id })}>{name}</button>
      {/each}
    </div>
    <p>{about[look.choice]}</p>
  </div>

  <div class="card box">
    <label class="row">
      <span>Calm pictures</span>
      <input class="switch" type="checkbox" role="switch" checked={look.calm} disabled={look.systemCalm}
        onchange={(e) => save({ calm: e.currentTarget.checked })} />
    </label>
    <p>{look.systemCalm ? "System animations are turned off." : "Scenes stay still and nothing fades."}</p>
  </div>
{/if}

{#if notice}<p class="ok" role="status">{notice}</p>{/if}
{#if error}<p class="error" role="status">{error}</p>{/if}

<style>
  .card.box.box { padding: 13px 14px; margin-bottom: 10px; }
  h3 { margin: 0 0 9px; font-size: 15px; font-weight: 500; }
  h4 { margin: 0; font-size: 13.5px; font-weight: 500; }
  .choices { display: grid; grid-template-columns: repeat(3, 1fr); gap: 4px; padding: 4px; border-radius: 19px; background: var(--tint); }
  .choices button { height: 31px; border-radius: 16px; font-size: 14.5px; }
  .choices .on { background: var(--accent); color: var(--on-accent); }
  .row { display: flex; align-items: center; justify-content: space-between; font-size: 15px; }
  p { margin: 8px 0 0; font-size: 13px; line-height: 1.35; }
  .ok, .error { text-align: center; margin-top: 6px; }
  .packs { display: grid; gap: 6px; }
  .pack { display: flex; align-items: center; justify-content: space-between; gap: 6px; padding: 6px 8px; border-radius: 12px; background: var(--tint); }
  .pack.on { outline: 2px solid var(--accent); }
  .use { display: flex; align-items: center; gap: 8px; font-size: 14px; flex: 1; text-align: left; }
  .dot { width: 10px; height: 10px; border-radius: 50%; border: 2px solid var(--accent); flex: none; }
  .pack.on .dot { background: var(--accent); }
  .acts { display: flex; gap: 4px; }
  .mini { font-size: 12px; padding: 4px 7px; border-radius: 8px; background: var(--paper); color: var(--accent); }
  .mini.warn { color: var(--warn); }
  .bar { display: flex; gap: 6px; margin-top: 10px; }
  .pill, .pick { display: inline-flex; align-items: center; height: 32px; padding: 0 12px; border-radius: 16px; background: var(--tint); color: var(--accent); font-size: 13.5px; cursor: pointer; }
  .pill.main { background: var(--accent); color: var(--on-accent); }
  .pick { position: relative; overflow: hidden; }
  .pick input { position: absolute; inset: 0; opacity: 0; font-size: 16px; cursor: pointer; }
  .head { display: flex; align-items: center; gap: 8px; margin-bottom: 6px; }
  .name { flex: 1; min-width: 0; height: 32px; padding: 0 10px; border-radius: 10px; border: 1px solid color-mix(in srgb, var(--accent) 30%, transparent); background: var(--tint); color: var(--ink); font: inherit; font-size: 14px; }
  .hint { margin: 0 0 10px; opacity: 0.85; }
  .phase { margin-top: 10px; padding-top: 10px; border-top: 1px solid color-mix(in srgb, var(--accent) 16%, transparent); }
  .phase-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  .empty { font-size: 12.5px; opacity: 0.7; margin-top: 4px; }
  .list { display: grid; gap: 8px; margin-top: 8px; }
  .item { display: flex; gap: 10px; align-items: center; padding: 6px; border-radius: 10px; background: var(--tint); }
  .item img { width: 56px; height: 50px; object-fit: cover; border-radius: 8px; flex: none; }
  .meta { flex: 1; display: flex; flex-direction: column; gap: 6px; min-width: 0; }
  .colors { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
  .colors label { display: inline-flex; align-items: center; gap: 3px; font-size: 11.5px; }
  .colors input[type="color"] { width: 22px; height: 22px; border: none; padding: 0; background: none; cursor: pointer; }
  .del { align-self: flex-start; font-size: 12px; color: var(--warn); }
</style>
