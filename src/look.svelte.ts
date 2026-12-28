import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { isNight, type Choice } from "./night";
import type { Scene } from "./scenes";

type LookPrefs = { look: Choice; calm: boolean };

const system = matchMedia("(prefers-reduced-motion: reduce)");
const prefs = $state<LookPrefs>({ look: "auto", calm: false });
let hour = $state(new Date().getHours());
let systemCalm = $state(system.matches);

export const look = {
  get choice() { return prefs.look; },
  get calmChosen() { return prefs.calm; },
  get systemCalm() { return systemCalm; },
  get night() { return isNight(prefs.look, hour); },
  /** Still pictures and no transitions, asked for here or in Windows. */
  get calm() { return prefs.calm || systemCalm; },
};

function use(p: LookPrefs) {
  prefs.look = p.look;
  prefs.calm = p.calm;
}

/** Both windows follow the same choice. Call once, before drawing anything. */
export async function followLook() {
  setInterval(() => (hour = new Date().getHours()), 30_000);
  system.addEventListener("change", () => (systemCalm = system.matches));
  $effect.root(() => { $effect(() => { document.documentElement.toggleAttribute("data-calm", look.calm); }); });
  await listen<LookPrefs>("prefs", (e) => use(e.payload));
  use(await invoke<LookPrefs>("prefs"));
}

export async function setLook(change: Partial<LookPrefs>) {
  const { taken: _, ...now } = await invoke<LookPrefs & { taken: string[] }>("prefs");
  use(await invoke<LookPrefs>("set_prefs", { prefs: { ...now, ...change } }));
}

/** Every colour of a window, for its outer element (class "skin"). */
export function skin(scene: Scene, night: boolean) {
  const { tint, accent } = night ? scene.night : scene;
  return night
    ? `--tint:${tint};--accent:${accent};--on-accent:${tint};--ink:#f1e9f8;--paper:color-mix(in srgb, ${tint} 88%, #fff);--warn:#ffb4a9;color-scheme:dark`
    : `--tint:${tint};--accent:${accent};--on-accent:#fff;--ink:#46325c;--paper:#fff;--warn:#b3261e;color-scheme:light`;
}
