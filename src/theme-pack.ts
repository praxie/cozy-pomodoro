/** Pure schema and validation for exportable Cozy Pomodoro theme packs. */
import type { Mode } from "./timer.svelte";

export type Scene = {
  id: string;
  mode: Mode;
  name?: string;
  src: string;
  tint: string;
  accent: string;
  night: { tint: string; accent: string };
  custom?: boolean;
};

export type ThemePack = {
  app: "cozy-pomodoro-theme";
  format: 1;
  id: string;
  name: string;
  builtIn?: boolean;
  scenes: Scene[];
};

const HEX = /^#[0-9a-fA-F]{6}$/;
const MODES = new Set<string>(["focus", "short", "long"]);
export const IMAGE_TYPES = ["image/gif", "image/webp", "image/png", "image/jpeg", "image/svg+xml"];
export const MAX_IMAGE_BYTES = 8 * 1024 * 1024;
export const MAX_SCENES = 30;
/** All packs together, as text. They also go in every backup, so they cannot grow forever. */
export const MAX_ALL = 60_000_000;
/** Names of the packs that come with the app, here and in its sister app. */
const RESERVED = ["frieren", "cozy-cat", "brisa"];
const SAFE_SRC = /^data:image\/(?:gif|webp|png|jpeg|svg\+xml);base64,[A-Za-z0-9+/=]+$/;

const cleanColor = (v: unknown, fallback: string) => (typeof v === "string" && HEX.test(v) ? v.toLowerCase() : fallback);
const cleanId = (v: unknown, fallback: string) => (typeof v === "string" && v.trim() ? v.trim().slice(0, 48) : fallback);

/** Never the id of a built-in pack: two packs with one id would break the list. */
export const freeId = (id: string) => (RESERVED.includes(id) ? `${id}-custom` : id);
export const packSize = (pack: ThemePack) => pack.scenes.reduce((sum, s) => sum + s.src.length, 0);

/** Checks a pack from a file, a backup or the disk. Throws "newer" or "other". Only our own packs may be empty. */
export function cleanPack(raw: unknown, mayBeEmpty = false): ThemePack {
  const p = raw as Partial<ThemePack> | null;
  if (!p || p.app !== "cozy-pomodoro-theme") throw "other";
  if (p.format !== 1) throw "newer";
  if (typeof p.name !== "string" || !p.name.trim() || !Array.isArray(p.scenes)) throw "other";
  if (p.scenes.length > MAX_SCENES || (!mayBeEmpty && p.scenes.length === 0)) throw "other";

  const used = new Set<string>();
  const scenes = p.scenes.map((raw: unknown, i): Scene => {
    const s = raw as Partial<Scene> | null;
    if (!s || typeof s.mode !== "string" || !MODES.has(s.mode)) throw "other";
    if (typeof s.src !== "string" || s.src.length > MAX_IMAGE_BYTES * 1.4 || !SAFE_SRC.test(s.src)) throw "other";
    const wanted = cleanId(s.id, `scene-${i + 1}`);
    let id = wanted;
    for (let n = 2; used.has(id); n++) id = `${wanted}-${n}`;
    used.add(id);
    return {
      id,
      mode: s.mode as Mode,
      name: typeof s.name === "string" ? s.name.trim().slice(0, 32) : undefined,
      src: s.src,
      tint: cleanColor(s.tint, "#f8eee3"),
      accent: cleanColor(s.accent, "#8a5a34"),
      night: {
        tint: cleanColor(s.night?.tint, "#2c231f"),
        accent: cleanColor(s.night?.accent, "#e6b98c"),
      },
      custom: true,
    };
  });

  return {
    app: "cozy-pomodoro-theme",
    format: 1,
    id: freeId(cleanId(p.id, `pack-${Date.now()}`)),
    name: p.name.trim().slice(0, 32),
    scenes,
  };
}

/** Validates and normalizes an imported JSON theme pack. Throws "newer" or "other". */
export function readThemePack(text: string): ThemePack {
  let raw: unknown;
  try { raw = JSON.parse(text); } catch { throw "other"; }
  return cleanPack(raw);
}

export function serializeThemePack(pack: ThemePack): string {
  const clean: ThemePack = {
    app: "cozy-pomodoro-theme",
    format: 1,
    id: pack.id,
    name: pack.name,
    scenes: pack.scenes.map(({ id, mode, name, src, tint, accent, night }) => ({
      id, mode, ...(name ? { name } : {}), src, tint, accent, night: { tint: night.tint, accent: night.accent },
    })),
  };
  return JSON.stringify(clean, null, 2);
}
