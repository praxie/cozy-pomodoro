/** Harmonious Day & Night palette extraction from any RGB colour or uploaded image. */

export type Palette = {
  tint: string;
  accent: string;
  night: { tint: string; accent: string };
};

function hslToHex(h: number, s: number, l: number): string {
  const hue = ((h % 360) + 360) % 360;
  const sat = Math.max(0, Math.min(100, s)) / 100;
  const lig = Math.max(0, Math.min(100, l)) / 100;
  const c = (1 - Math.abs(2 * lig - 1)) * sat;
  const x = c * (1 - Math.abs(((hue / 60) % 2) - 1));
  const m = lig - c / 2;
  let r = 0, g = 0, b = 0;
  if (hue < 60) [r, g, b] = [c, x, 0];
  else if (hue < 120) [r, g, b] = [x, c, 0];
  else if (hue < 180) [r, g, b] = [0, c, x];
  else if (hue < 240) [r, g, b] = [0, x, c];
  else if (hue < 300) [r, g, b] = [x, 0, c];
  else [r, g, b] = [c, 0, x];
  const hex = (n: number) => Math.round((n + m) * 255).toString(16).padStart(2, "0");
  return `#${hex(r)}${hex(g)}${hex(b)}`;
}

export function rgbToHsl(r: number, g: number, b: number): [number, number, number] {
  const rn = r / 255, gn = g / 255, bn = b / 255;
  const max = Math.max(rn, gn, bn), min = Math.min(rn, gn, bn);
  const d = max - min;
  const l = (max + min) / 2;
  if (d === 0) return [30, 0, l * 100];
  const s = d / (1 - Math.abs(2 * l - 1));
  let h = 0;
  if (max === rn) h = 60 * (((gn - bn) / d) % 6);
  else if (max === gn) h = 60 * ((bn - rn) / d + 2);
  else h = 60 * ((rn - gn) / d + 4);
  return [(h + 360) % 360, s * 100, l * 100];
}

/** Builds a high-contrast Day & Night palette anchored to a base RGB colour. */
export function paletteFromRgb(r: number, g: number, b: number): Palette {
  const [h, s] = rgbToHsl(r, g, b);
  const sat = s < 8 ? 22 : Math.min(68, Math.max(28, s));
  return {
    tint: hslToHex(h, Math.min(55, sat * 0.75), 94),
    accent: hslToHex(h, Math.min(65, sat * 0.95), 37),
    night: {
      tint: hslToHex(h, Math.min(35, sat * 0.55), 16),
      accent: hslToHex(h, Math.min(72, sat * 1.05), 76),
    },
  };
}

/** Samples dominant colours from an image URL / data URL in the browser. */
export async function extractPaletteFromImage(src: string): Promise<Palette> {
  const img = new Image();
  img.crossOrigin = "anonymous";
  img.src = src;
  await img.decode();
  const size = 32;
  const canvas = document.createElement("canvas");
  canvas.width = size;
  canvas.height = size;
  const ctx = canvas.getContext("2d");
  if (!ctx) return paletteFromRgb(180, 120, 80);
  ctx.drawImage(img, 0, 0, size, size);
  const { data } = ctx.getImageData(0, 0, size, size);
  let rSum = 0, gSum = 0, bSum = 0, weightSum = 0;
  for (let i = 0; i < data.length; i += 4) {
    const a = data[i + 3];
    if (a < 128) continue;
    const r = data[i], g = data[i + 1], b = data[i + 2];
    const [, s, l] = rgbToHsl(r, g, b);
    // Prefer moderately saturated, mid-tone pixels over pure white/black backgrounds.
    const mid = 1 - Math.abs(l - 50) / 55;
    const weight = Math.max(0.1, (s / 100) * 2 + Math.max(0, mid));
    rSum += r * weight;
    gSum += g * weight;
    bSum += b * weight;
    weightSum += weight;
  }
  if (!weightSum) return paletteFromRgb(180, 120, 80);
  return paletteFromRgb(rSum / weightSum, gSum / weightSum, bSum / weightSum);
}
