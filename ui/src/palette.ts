// A comfortable reading palette from a book cover's main color.
//
// 1. Soften the background: cap saturation (no neon) and move lightness out of
//    the harsh middle band into a calm dark or calm light range.
// 2. Derive the text from the background: same hue, little saturation, and the
//    lightness that gives a target WCAG contrast. Text is never pure white or
//    black, which glares on colored ground.
//    body >= 10:1, secondary >= 6.5:1, faint and accent >= 5.6:1. Small text also sits
//    on cards and selected chips, which take up to 1 off the contrast, and must stay
//    above 4.5:1 there.

export type RGB = [number, number, number];
export type Palette = {
  bg: RGB;
  light: boolean;
  text: string;
  muted: string;
  faint: string;
  accent: string;
  hue: number;
};

export function toHsl([r, g, b]: RGB): [number, number, number] {
  const [R, G, B] = [r / 255, g / 255, b / 255];
  const max = Math.max(R, G, B), min = Math.min(R, G, B);
  const l = (max + min) / 2;
  if (max === min) return [0, 0, l];
  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  const h = max === R ? ((G - B) / d + 6) % 6 : max === G ? (B - R) / d + 2 : (R - G) / d + 4;
  return [h * 60, s, l];
}

export function toRgb(h: number, s: number, l: number): RGB {
  const k = (n: number) => (n + h / 30) % 12;
  const a = s * Math.min(l, 1 - l);
  const f = (n: number) => l - a * Math.max(-1, Math.min(k(n) - 3, 9 - k(n), 1));
  return [f(0), f(8), f(4)].map((v) => Math.round(v * 255)) as RGB;
}

const luminance = (rgb: RGB) => {
  const c = rgb.map((v) => ((v /= 255) <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
};

export function contrast(a: RGB, b: RGB) {
  const [x, y] = [luminance(a), luminance(b)].sort((m, n) => n - m);
  return (x + 0.05) / (y + 0.05);
}

/** The color of hue `h` and saturation `s` closest to the background that still reaches `target` contrast. */
function readable(bg: RGB, light: boolean, h: number, s: number, target: number): RGB {
  // Walk lightness from the background toward black (light ground) or white (dark ground).
  for (let i = 0; i <= 100; i++) {
    const l = light ? toHsl(bg)[2] * (1 - i / 100) : toHsl(bg)[2] + (1 - toHsl(bg)[2]) * (i / 100);
    const c = toRgb(h, s, l);
    if (contrast(c, bg) >= target) return c;
  }
  return light ? [0, 0, 0] : [255, 255, 255];
}

const css = ([r, g, b]: RGB) => `rgb(${r} ${g} ${b})`;

export function palette(cover: RGB): Palette {
  const [h, s, l] = toHsl(cover);
  // Light covers become pale paper, everything else a deep calm tone.
  const light = l > 0.55;
  // Lightness alone misjudges brightness (yellow looks far lighter than blue at the
  // same value), so the background is moved until its luminance is in a calm band.
  const sat = Math.min(s, light ? 0.5 : 0.42);
  let bl = light ? Math.min(0.9, Math.max(0.8, l)) : Math.min(0.24, Math.max(0.12, l));
  while (light ? luminance(toRgb(h, sat, bl)) < 0.55 && bl < 0.95 : luminance(toRgb(h, sat, bl)) > 0.03 && bl > 0.08) bl += light ? 0.01 : -0.01;
  const soft = toRgb(h, sat, bl);
  return {
    bg: soft,
    light,
    hue: Math.round(h),
    text: css(readable(soft, light, h, 0.14, 10.5)),
    muted: css(readable(soft, light, h, 0.12, 6.8)),
    faint: css(readable(soft, light, h, 0.1, 5.8)),
    accent: css(readable(soft, light, h, 0.75, 6)),
  };
}

/** The cover palette as CSS variables; tokens.css turns them into the semantic roles. */
export function themeVars(p: Palette) {
  return {
    "--book-rgb": p.bg.join(" "),
    "--book-bg": `rgb(${p.bg.join(" ")})`,
    "--text": p.text,
    "--muted": p.muted,
    "--faint": p.faint,
    "--accent": p.accent,
    "--accent-strong": p.accent,
    "--accent-soft": `color-mix(in srgb, ${p.accent} 15%, transparent)`,
    "--on-accent": `rgb(${p.bg.join(" ")})`,
  };
}

// Self-check: `node ui/src/palette.ts`. Every cover color, however loud, must read comfortably.
if ((globalThis as { process?: { argv: string[] } }).process?.argv[1]?.endsWith("palette.ts")) {
  const loud: RGB[] = [[255, 0, 0], [0, 255, 0], [255, 255, 0], [255, 0, 255], [0, 255, 255], [0, 0, 255], [255, 255, 255], [0, 0, 0], [128, 128, 128], [95, 150, 195], [140, 120, 100]];
  for (const c of loud) {
    const p = palette(c);
    const [, s, l] = toHsl(p.bg);
    const num = (v: string) => v.match(/\d+/g)!.map(Number) as RGB;
    const [t, m, f, a] = [p.text, p.muted, p.faint, p.accent].map((v) => contrast(num(v), p.bg));
    if (s > 0.51 || (l > 0.24 && l < 0.8) || (p.light ? luminance(p.bg) < 0.5 : luminance(p.bg) > 0.035) || t < 10 || m < 6.5 || f < 5.6 || a < 5.6 || num(p.text).every((v) => v === 255 || v === 0))
      throw new Error(`${c} -> ${JSON.stringify(p)} (${[t, m, f, a].map((x) => x.toFixed(1))})`);
  }
  console.log("palette ok");
}
