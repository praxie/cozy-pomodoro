/** Reactive theme packs with IndexedDB storage and cross-window sync. */
import { extractPaletteFromImage } from "./palette";
import { readThemePack, serializeThemePack, type Scene, type ThemePack } from "./theme-pack";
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

const ACTIVE_KEY = "cozy-pomodoro-active-theme";
const DB_NAME = "cozy-pomodoro-themes";
const STORE = "packs";
const MAX_IMAGE_BYTES = 8 * 1024 * 1024;

let customPacks = $state<ThemePack[]>([]);
let activeId = $state<string>(typeof localStorage !== "undefined" ? localStorage.getItem(ACTIVE_KEY) ?? builtInPack.id : builtInPack.id);

const channel = typeof BroadcastChannel !== "undefined" ? new BroadcastChannel(DB_NAME) : null;

function openThemeDb(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const req = indexedDB.open(DB_NAME, 1);
    req.onupgradeneeded = () => { req.result.createObjectStore(STORE, { keyPath: "id" }); };
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
}

async function readAllCustom(): Promise<ThemePack[]> {
  if (typeof indexedDB === "undefined") return [];
  const db = await openThemeDb();
  return new Promise((resolve, reject) => {
    const tx = db.transaction(STORE, "readonly");
    const req = tx.objectStore(STORE).getAll() as IDBRequest<ThemePack[]>;
    tx.oncomplete = () => resolve(req.result ?? []);
    tx.onerror = tx.onabort = () => reject(tx.error);
  });
}

async function putCustom(pack: ThemePack): Promise<void> {
  const db = await openThemeDb();
  await new Promise<void>((resolve, reject) => {
    const tx = db.transaction(STORE, "readwrite");
    tx.objectStore(STORE).put($state.snapshot(pack));
    tx.oncomplete = () => resolve();
    tx.onerror = tx.onabort = () => reject(tx.error);
  });
}

async function removeCustom(id: string): Promise<void> {
  const db = await openThemeDb();
  await new Promise<void>((resolve, reject) => {
    const tx = db.transaction(STORE, "readwrite");
    tx.objectStore(STORE).delete(id);
    tx.oncomplete = () => resolve();
    tx.onerror = tx.onabort = () => reject(tx.error);
  });
}

function broadcast() {
  channel?.postMessage({ activeId });
}

if (channel) {
  channel.onmessage = () => { void loadThemes(); };
}
if (typeof window !== "undefined") {
  window.addEventListener("storage", (e) => {
    if (e.key === ACTIVE_KEY && e.newValue) activeId = e.newValue;
  });
}

export async function loadThemes() {
  try {
    customPacks = await readAllCustom();
    const saved = localStorage.getItem(ACTIVE_KEY);
    if (saved && (saved === builtInPack.id || customPacks.some((p) => p.id === saved))) {
      activeId = saved;
    } else {
      activeId = builtInPack.id;
    }
  } catch (e) {
    console.error("themes", e);
  }
}

export const themes = {
  get packs(): ThemePack[] { return [builtInPack, ...customPacks]; },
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

export async function fileToScene(file: File, mode: Mode): Promise<Scene> {
  if (file.size > MAX_IMAGE_BYTES) throw new Error("Image is larger than 8 MB.");
  const src = await new Promise<string>((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(file);
  });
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
  // Avoid clobbering an existing pack with the same ID.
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
