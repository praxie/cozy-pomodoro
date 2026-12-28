/** Reactive theme packs with IndexedDB storage and cross-window sync. */
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { extractPaletteFromImage } from "./palette";
import { dropPack, readPacks } from "./theme-db";
import {
  cleanPack, IMAGE_TYPES, MAX_ALL, MAX_IMAGE_BYTES, packSize, readThemePack, serializeThemePack, type Scene, type ThemePack,
} from "./theme-pack";
import type { Mode } from "./timer.svelte";

const base = (file: string) => `${import.meta.env.BASE_URL}scenes/${file}`;

export const builtInPack: ThemePack = {
  app: "cozy-pomodoro-theme",
  format: 1,
  id: "cozy-cat",
  name: "Cozy Cat",
  builtIn: true,
  scenes: [
    {
      id: "desk-cat", mode: "focus", name: "Sunny desk", src: base("desk-cat.svg"),
      tint: "#f8eee3", accent: "#8a5a34",
      night: { tint: "#2c231f", accent: "#e6b98c" },
    },
    {
      id: "rain-study", mode: "focus", name: "Rainy study", src: base("rain-study.svg"),
      tint: "#e9f3eb", accent: "#396e4b",
      night: { tint: "#1c2b22", accent: "#98d4ab" },
    },
    {
      id: "tea-break", mode: "short", name: "Tea & croissant", src: base("tea-break.svg"),
      tint: "#fbeaf0", accent: "#a83a5b",
      night: { tint: "#2e1f2e", accent: "#f2a3bb" },
    },
    {
      id: "window-nook", mode: "short", name: "Window nook", src: base("window-nook.svg"),
      tint: "#f3eafb", accent: "#7d55a8",
      night: { tint: "#282038", accent: "#cdaef2" },
    },
    {
      id: "lantern-nap", mode: "long", name: "Lantern nap", src: base("lantern-nap.svg"),
      tint: "#fbf2dc", accent: "#8a6012",
      night: { tint: "#2b2518", accent: "#ecc56f" },
    },
    {
      id: "starry-rest", mode: "long", name: "Starry window", src: base("starry-rest.svg"),
      tint: "#e8eef8", accent: "#4f689c",
      night: { tint: "#1c2538", accent: "#a9c2f2" },
    },
  ],
};

export const brisaPack: ThemePack = {
  app: "cozy-pomodoro-theme",
  format: 1,
  id: "brisa",
  name: "Brisa",
  builtIn: true,
  scenes: [
    {
      id: "brisa-grimoire", mode: "focus", name: "Grimoire study", src: base("brisa-grimoire.svg"),
      tint: "#f3eafb", accent: "#714b9e",
      night: { tint: "#261d36", accent: "#cbaef2" },
    },
    {
      id: "brisa-herbarium", mode: "focus", name: "Herbarium notes", src: base("brisa-herbarium.svg"),
      tint: "#e9f4ec", accent: "#396e4d",
      night: { tint: "#1a2b22", accent: "#98d4ad" },
    },
    {
      id: "brisa-brew", mode: "short", name: "Berry tea", src: base("brisa-brew.svg"),
      tint: "#fbeaf0", accent: "#9e3d5e",
      night: { tint: "#2e1d28", accent: "#f2a3be" },
    },
    {
      id: "brisa-meadow", mode: "short", name: "Flower meadow", src: base("brisa-meadow.svg"),
      tint: "#e8f1fb", accent: "#3e629c",
      night: { tint: "#1c2638", accent: "#a3c2f5" },
    },
    {
      id: "brisa-campfire", mode: "long", name: "Campfire rest", src: base("brisa-campfire.svg"),
      tint: "#fbf0dc", accent: "#8c5918",
      night: { tint: "#2b2217", accent: "#f0c271" },
    },
    {
      id: "brisa-moonlight", mode: "long", name: "Moonlight nap", src: base("brisa-moonlight.svg"),
      tint: "#eaeafb", accent: "#4d529c",
      night: { tint: "#1d1f38", accent: "#b0b4f5" },
    },
  ],
};

const builtInPacks: ThemePack[] = [builtInPack, brisaPack];

const ACTIVE_KEY = "cozy-pomodoro-active-theme";

let customPacks = $state<ThemePack[]>([]);
let activeId = $state<string>(typeof localStorage !== "undefined" ? localStorage.getItem(ACTIVE_KEY) ?? builtInPack.id : builtInPack.id);

const channel = typeof BroadcastChannel !== "undefined" ? new BroadcastChannel("cozy-pomodoro-themes") : null;

const putCustom = (pack: ThemePack) => invoke("save_pack", { id: pack.id, pack: JSON.stringify(pack) });
const removeCustom = (id: string) => invoke("delete_pack", { id });

/** The first versions with packs kept them in the web view, out of the reach of the daily copy. */
async function moveOldPacks() {
  if (!("__TAURI_INTERNALS__" in window)) return;
  for (const old of await readPacks()) {
    await putCustom(cleanPack(old, true));
    await dropPack((old as ThemePack).id);
  }
}

async function readAllCustom(): Promise<ThemePack[]> {
  await moveOldPacks().catch((e) => console.error("old packs", e));
  const packs: ThemePack[] = [];
  for (const text of await invoke<string[]>("packs")) {
    try {
      const raw = JSON.parse(text) as ThemePack;
      const pack = cleanPack(raw, true);
      // Imported before ids were checked, for instance with the id of a built-in pack.
      if (raw.id !== pack.id) { await putCustom(pack); await removeCustom(raw.id); }
      if (!packs.some((p) => p.id === pack.id)) packs.push(pack);
    } catch (e) { console.error("pack", e); }
  }
  return packs;
}

function broadcast() {
  channel?.postMessage({ activeId });
}

if (channel) {
  channel.onmessage = () => { void loadThemes(); };
}
// A restored backup may bring other packs.
void listen("packs", () => { void loadThemes(); });
if (typeof window !== "undefined") {
  window.addEventListener("storage", (e) => {
    if (e.key === ACTIVE_KEY && e.newValue) activeId = e.newValue;
  });
}

export async function loadThemes() {
  try {
    customPacks = await readAllCustom();
    const saved = localStorage.getItem(ACTIVE_KEY);
    if (saved && (builtInPacks.some((p) => p.id === saved) || customPacks.some((p) => p.id === saved))) {
      activeId = saved;
    } else {
      activeId = builtInPack.id;
    }
  } catch (e) {
    console.error("themes", e);
  }
}

export const themes = {
  get packs(): ThemePack[] { return [...builtInPacks, ...customPacks]; },
  get activeId(): string { return activeId; },
  get active(): ThemePack { return this.packs.find((p) => p.id === activeId) ?? builtInPack; },
};

export function selectTheme(id: string) {
  if (!themes.packs.some((p) => p.id === id)) return;
  activeId = id;
  localStorage.setItem(ACTIVE_KEY, id);
  broadcast();
}

export async function saveCustomTheme(pack: ThemePack): Promise<ThemePack> {
  const clean: ThemePack = {
    app: "cozy-pomodoro-theme",
    format: 1,
    id: pack.id,
    name: pack.name.trim() || "My theme",
    scenes: pack.scenes.map((s) => ({ ...s, night: { ...s.night }, custom: true })),
  };
  const others = customPacks.filter((p) => p.id !== clean.id).reduce((sum, p) => sum + packSize(p), 0);
  if (others + packSize(clean) > MAX_ALL) throw "full";
  await putCustom(clean);
  const idx = customPacks.findIndex((p) => p.id === clean.id);
  if (idx >= 0) customPacks[idx] = clean;
  else customPacks = [...customPacks, clean];
  broadcast();
  return clean;
}

export async function createEmptyTheme(name = "My Theme"): Promise<ThemePack> {
  const pack: ThemePack = {
    app: "cozy-pomodoro-theme",
    format: 1,
    id: `pack-${Date.now()}`,
    name,
    scenes: [],
  };
  await saveCustomTheme(pack);
  selectTheme(pack.id);
  return pack;
}

export async function deleteCustomTheme(id: string) {
  await removeCustom(id);
  customPacks = customPacks.filter((p) => p.id !== id);
  if (activeId === id) selectTheme(builtInPack.id);
  else broadcast();
}

/** Rejects when the browser cannot show it. */
async function mustBeImage(src: string) {
  const img = new Image();
  img.src = src;
  await img.decode();
}

/** Throws "big" or "image" when the file cannot be used. */
export async function fileToScene(file: File, mode: Mode): Promise<Scene> {
  if (!IMAGE_TYPES.includes(file.type) || !file.size) throw "image";
  if (file.size > MAX_IMAGE_BYTES) throw "big";
  const src = await new Promise<string>((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(file);
  });
  await mustBeImage(src).catch(() => { throw "image"; });
  const palette = await extractPaletteFromImage(src).catch(() => ({
    tint: "#f8eee3", accent: "#8a5a34", night: { tint: "#2c231f", accent: "#e6b98c" },
  }));
  const name = file.name.replace(/\.[^.]+$/, "").slice(0, 28) || "Scene";
  return {
    id: `custom-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
    mode,
    name,
    src,
    tint: palette.tint,
    accent: palette.accent,
    night: palette.night,
    custom: true,
  };
}

export async function importThemePack(text: string): Promise<ThemePack> {
  const pack = readThemePack(text);
  for (const s of pack.scenes) await mustBeImage(s.src).catch(() => { throw "other"; });
  // Never replaces a pack that is already here.
  if (customPacks.some((p) => p.id === pack.id)) pack.id = `pack-${Date.now()}`;
  await saveCustomTheme(pack);
  selectTheme(pack.id);
  return pack;
}

export function exportThemePackJson(pack: ThemePack): string {
  return serializeThemePack(pack);
}

/** Returns scenes for the given mode from the active pack, falling back to Cozy Cat if empty. */
export function scenesFor(mode: Mode): Scene[] {
  const list = themes.active.scenes.filter((s) => s.mode === mode);
  return list.length > 0 ? list : builtInPack.scenes.filter((s) => s.mode === mode);
}

export const scenes = builtInPack.scenes;
export type { Scene, ThemePack };
