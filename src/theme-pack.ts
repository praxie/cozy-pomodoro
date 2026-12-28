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
const SAFE_SRC = /^(data:image\/(?:gif|webp|png|jpeg|svg\+xml);base64,[A-Za-z0-9+/=]+|\.\/scenes\/[A-Za-z0-9._-]+\.(?:svg|webp|png|gif|jpg))$/;

const cleanColor = (v: unknown, fallback: string) => (typeof v === "string" && HEX.test(v) ? v.toLowerCase() : fallback);

/** Validates and normalizes an imported JSON theme pack. Throws "newer" or "other". */
export function readThemePack(text: string): ThemePack {
  let raw: unknown;
  try { raw = JSON.parse(text); } catch { throw "other"; }
  const p = raw as Partial<ThemePack> | null;
  if (!p || p.app !== "cozy-pomodoro-theme") throw "other";
  if (p.format !== 1) throw "newer";
  if (typeof p.name !== "string" || !p.name.trim() || !Array.isArray(p.scenes) || p.scenes.length === 0) throw "other";
  if (p.scenes.length > 30) throw "other";

  const scenes: Scene[] = [];
  for (let i = 0; i < p.scenes.length; i++) {
    const s = p.scenes[i] as Partial<Scene> | null;
    if (!s || typeof s.mode !== "string" || !MODES.has(s.mode)) throw "other";
    if (typeof s.src !== "string" || !SAFE_SRC.test(s.src)) throw "other";
    scenes.push({
      id: typeof s.id === "string" && s.id.trim() ? s.id.trim().slice(0, 48) : `scene-${i + 1}`,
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
    });
  }

  return {
    app: "cozy-pomodoro-theme",
    format: 1,
    id: typeof p.id === "string" && p.id.trim() && p.id !== "cozy-cat" ? p.id.trim().slice(0, 48) : `pack-${Date.now()}`,
    name: p.name.trim().slice(0, 32),
    scenes,
  };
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
