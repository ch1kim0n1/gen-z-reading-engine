// The world as a still picture, without WebGL: same land, same colors, same
// places. Used when 3D is off, missing or lost.

import type { PlanetDetail } from "../api";
import { ROCK } from "./families";
import { dot, LANDMARKS, makeLand, painter, type RGB, STAGES, unit, type V3 } from "./geometry";

export type Spot = { landmark: (typeof LANDMARKS)[number]; x: number; y: number };

/** Draws the world into `canvas` and says where the visible landmarks are, from 0 to 1 across it. */
export function drawFlat(canvas: HTMLCanvasElement, detail: PlanetDetail, size: number): Spot[] {
  const land = makeLand(detail.seed, detail.family);
  const life = STAGES[detail.stage].life;
  const g = land.style.ground[1];
  const paint = painter(land, ROCK, [1, 3, 5].map((i) => parseInt(g.slice(i, i + 2), 16) / 255) as RGB);
  canvas.width = canvas.height = size;
  const c = canvas.getContext("2d")!;
  const r = size * 0.4;
  const mid = size / 2;
  // Turned so that the library is in front, a little above the middle.
  const s = land.sites[0];
  const [yaw, pitch] = [Math.atan2(-s[0], s[2]), Math.atan2(s[1], Math.hypot(s[0], s[2])) - 0.35];
  const [cy, sy, cp, sp] = [Math.cos(yaw), Math.sin(yaw), Math.cos(pitch), Math.sin(pitch)];
  const toWorld = ([x, y, z]: V3): V3 => {
    const [y1, z1] = [y * cp + z * sp, -y * sp + z * cp];
    return [x * cy - z1 * sy, y1, x * sy + z1 * cy];
  };
  const toView = ([x, y, z]: V3): V3 => {
    const [x1, z1] = [x * cy + z * sy, -x * sy + z * cy];
    return [x1, y * cp - z1 * sp, y * sp + z1 * cp];
  };
  if (life > 0) {
    const glow = c.createRadialGradient(mid, mid, r * 0.96, mid, mid, r * 1.2);
    glow.addColorStop(0, `${land.style.sky}88`);
    glow.addColorStop(1, `${land.style.sky}00`);
    c.fillStyle = glow;
    c.fillRect(0, 0, size, size);
  }
  const image = c.getImageData(0, 0, size, size);
  const sun = unit([-0.6, 0.5, 0.65]);
  for (let py = 0; py < size; py++) {
    for (let px = 0; px < size; px++) {
      const [x, y] = [(px + 0.5 - mid) / r, (mid - py - 0.5) / r];
      const q = x * x + y * y;
      if (q > 1) continue;
      const v: V3 = [x, y, Math.sqrt(1 - q)];
      const d = toWorld(v);
      const h = land.height(d);
      // Water where the ground is under it; bare rock has none.
      const wet = life > 0 && h < land.sea;
      const col = paint(d, wet ? land.sea - 0.02 : h, life);
      const bump = wet ? 0 : (h - land.height(toWorld(unit([v[0] - 0.02, v[1] + 0.02, v[2]])))) * 9;
      const lit = Math.max(0.09, dot(v, sun) * 1.15 + 0.1 + bump) * 255;
      const edge = Math.min(1, (1 - Math.sqrt(q)) * r);
      const i = (py * size + px) * 4;
      for (let k = 0; k < 3; k++) image.data[i + k] = Math.min(255, col[k] * lit) * edge + image.data[i + k] * (1 - edge);
      image.data[i + 3] = Math.max(image.data[i + 3], 255 * edge);
    }
  }
  c.putImageData(image, 0, 0);
  const spots: Spot[] = [];
  LANDMARKS.forEach((landmark, i) => {
    const here = detail.inventory.find((x) => x.landmark === landmark);
    const v = toView(land.sites[i]);
    if (v[2] > 0.12 && (here?.populated || landmark === "library")) spots.push({ landmark, x: 0.5 + v[0] * 0.4, y: 0.5 - v[1] * 0.4 });
  });
  return spots;
}
