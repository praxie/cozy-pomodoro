import assert from "node:assert/strict";
import test from "node:test";
import { paletteFromRgb, rgbToHsl } from "../../src/palette.ts";
import { cleanPack, readThemePack, serializeThemePack, type ThemePack } from "../../src/theme-pack.ts";

test("paletteFromRgb produces valid hex colours for day and night", () => {
  const hex = /^#[0-9a-f]{6}$/;
  for (const [r, g, b] of [[240, 160, 100], [90, 150, 110], [128, 128, 128], [20, 40, 200]]) {
    const p = paletteFromRgb(r, g, b);
    assert.match(p.tint, hex);
    assert.match(p.accent, hex);
    assert.match(p.night.tint, hex);
    assert.match(p.night.accent, hex);
    assert.notEqual(p.tint, p.accent);
    assert.notEqual(p.night.tint, p.night.accent);
  }
  const [h] = rgbToHsl(255, 0, 0);
  assert.equal(Math.round(h), 0);
});

test("theme pack round-trip serialization and validation", () => {
  const sample: ThemePack = {
    app: "cozy-pomodoro-theme",
    format: 1,
    id: "pack-lofi",
    name: "Lo-fi Desk",
    scenes: [
      {
        id: "s1",
        mode: "focus",
        name: "Desk",
        src: "data:image/gif;base64,R0lGODlhAQABAAAAACw=",
        tint: "#f8eee3",
        accent: "#8a5a34",
        night: { tint: "#2c231f", accent: "#e6b98c" },
      },
    ],
  };

  const json = serializeThemePack(sample);
  const parsed = readThemePack(json);
  assert.equal(parsed.name, "Lo-fi Desk");
  assert.equal(parsed.scenes.length, 1);
  assert.equal(parsed.scenes[0].mode, "focus");
  assert.equal(parsed.scenes[0].custom, true);

  assert.throws(() => readThemePack("{}"), (e) => e === "other");
  assert.throws(() => readThemePack(JSON.stringify({ ...sample, format: 99 })), (e) => e === "newer");
  assert.throws(() => readThemePack(JSON.stringify({ ...sample, scenes: [{ ...sample.scenes[0], src: "javascript:alert(1)" }] })), (e) => e === "other");
});

const scene = (id: string) => ({ id, mode: "focus", src: "data:image/png;base64,AAAA", tint: "#ffffff", accent: "#000000", night: { tint: "#000000", accent: "#ffffff" } });
const pack = (id: string, scenes: unknown[]) => ({ app: "cozy-pomodoro-theme", format: 1, id, name: "P", scenes });

test("an imported pack never takes the id of a built-in one, or repeats a scene id", () => {
  for (const id of ["frieren", "cozy-cat", "brisa"]) assert.equal(cleanPack(pack(id, [scene("a")])).id, `${id}-custom`);
  const ids = cleanPack(pack("x", [scene("a"), scene("a-2"), scene("a"), scene("")])).scenes.map((s) => s.id);
  assert.equal(new Set(ids).size, 4);
  assert.deepEqual(cleanPack(cleanPack(pack("brisa", [scene("a"), scene("a")]))), cleanPack(pack("brisa", [scene("a"), scene("a")])));
});

test("only our own packs may be empty", () => {
  assert.throws(() => cleanPack(pack("x", [])), (e) => e === "other");
  assert.deepEqual(cleanPack(pack("x", []), true).scenes, []);
});
