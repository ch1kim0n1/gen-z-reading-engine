// The land of a world. Pure: the scene, the flat view and the tests read the
// same height function, so a building stands on the ground it is drawn on.

import type { LandmarkKind, TerrainStage } from "../api";
import { FAMILIES, type Style } from "./families";
import type { PlanetFamily } from "../api";
import { layered, noise, stream } from "./seed";

export type V3 = [number, number, number];

export const LANDMARKS: readonly LandmarkKind[] = ["library", "observatory", "training", "theater", "broadcast", "archive"];

/** Radius of the ground under a landmark, as an angle. */
export const SITE = 0.2;

export type Land = {
  style: Style;
  /** Ground height over the mean radius 1. */
  height: (d: V3) => number;
  /** Height of the water's surface over radius 1. */
  sea: number;
  /** Where the six landmarks stand, in LANDMARKS order. The same at every stage. */
  sites: V3[];
  /** Craters: 0 is none, 1 is the rim, -1 the floor. Seen only on bare rock. */
  crater: (d: V3) => number;
  /** Small color variation, -1 to 1. */
  grain: (d: V3) => number;
};

export const dot = (a: V3, b: V3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const unit = ([x, y, z]: V3): V3 => {
  const l = Math.hypot(x, y, z) || 1;
  return [x / l, y / l, z / l];
};
const cross = (a: V3, b: V3): V3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
export const angle = (a: V3, b: V3) => Math.acos(Math.max(-1, Math.min(1, dot(a, b))));

/** A direction any random triple gives, evenly over the sphere. */
export function direction(r: () => number): V3 {
  const z = r() * 2 - 1;
  const a = r() * Math.PI * 2;
  const s = Math.sqrt(1 - z * z);
  return [s * Math.cos(a), z, s * Math.sin(a)];
}

/** The point `by` radians from `d`, toward compass bearing `turn`. */
export function step(d: V3, turn: number, by: number): V3 {
  const side = unit(cross(Math.abs(d[1]) > 0.9 ? [1, 0, 0] : [0, 1, 0], d));
  const up = cross(d, side);
  const [c, s] = [Math.cos(by), Math.sin(by)];
  const [x, y] = [Math.cos(turn) * s, Math.sin(turn) * s];
  return unit([d[0] * c + side[0] * x + up[0] * y, d[1] * c + side[1] * x + up[1] * y, d[2] * c + side[2] * x + up[2] * y]);
}

const smooth = (a: number, b: number, x: number) => {
  const t = Math.max(0, Math.min(1, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};

export function makeLand(seed: string, family: PlanetFamily): Land {
  const style = FAMILIES[family];
  const { scale, height: tall, cut } = style.land;
  const big = noise(seed, "land");
  const fine = noise(seed, "detail");
  const tint = noise(seed, "grain");

  const shape = (d: V3): number => {
    const [x, y, z] = [d[0] * scale, d[1] * scale, d[2] * scale];
    // Bent coordinates give coasts with bays instead of round blobs.
    const bend = big(x * 1.3 + 40, y * 1.3, z * 1.3) * 0.45;
    let h = layered(big, x + bend, y - bend, z + bend, 5);
    if (cut === "ridges") h = h * 0.55 + (0.5 - Math.abs(layered(fine, x * 1.4, y * 1.4, z * 1.4, 4))) * 0.7 - 0.1;
    if (cut === "terraces") {
      const s = h * 6;
      h = (Math.floor(s) + smooth(0.55, 1, s - Math.floor(s))) / 6;
    }
    if (cut === "facets") h = h * 0.8 + Math.abs(layered(fine, x * 1.8, y * 1.8, z * 1.8, 2)) * 0.45 - 0.1;
    return Math.max(-0.85, Math.min(1.1, h)) * tall;
  };
  const sea = style.land.sea * tall;

  // One landmark near each end of three axes, so any two stay well apart. Of a
  // few spots around each, the best land wins; a drowned one is raised below.
  const pick = stream(seed, "sites");
  const axis = direction(pick);
  const across = step(axis, pick() * Math.PI * 2, Math.PI / 2);
  const third = cross(axis, across);
  const back = (d: V3): V3 => [-d[0], -d[1], -d[2]];
  const sites = [axis, across, third, back(axis), back(across), back(third)].map((base) => {
    let best = base;
    let score = -Infinity;
    for (let i = 0; i < 7; i++) {
      const d = i ? step(base, pick() * Math.PI * 2, pick() * 0.3) : base;
      const h = shape(d);
      // Above the water but not on a peak.
      const s = h > sea + 0.008 ? 1 - Math.abs(h - sea - tall * 0.3) / tall : -1 + (h - sea);
      if (s > score) [best, score] = [d, s];
    }
    return best;
  });
  const levels = sites.map((d) => Math.max(sea + 0.014, Math.min(shape(d), sea + tall * 0.55)));

  const height = (d: V3): number => {
    let h = shape(d);
    for (let i = 0; i < sites.length; i++) {
      const near = dot(d, sites[i]);
      if (near < 0.9) continue;
      const a = Math.acos(Math.min(1, near));
      const flat = 1 - smooth(SITE * 0.95, SITE * 1.7, a);
      h += (levels[i] - h) * flat;
    }
    return h;
  };

  const rocks = stream(seed, "craters");
  const craters = Array.from({ length: 34 }, () => ({ at: direction(rocks), size: 0.05 + rocks() ** 3 * 0.24 }));
  const crater = (d: V3): number => {
    let out = 0;
    for (const c of craters) {
      const a = angle(d, c.at) / c.size;
      if (a > 1.35) continue;
      const v = a < 0.8 ? -1 + 0.35 * a : a < 1 ? -0.72 + (a - 0.8) * 8.6 : 1 - (a - 1) / 0.35;
      if (Math.abs(v) > Math.abs(out)) out = v;
    }
    return out;
  };
  const grain = (d: V3) => layered(tint, d[0] * 5, d[1] * 5, d[2] * 5, 3);
  return { style, height, sea, sites, crater, grain };
}

/** How far a stage has come. Later stages keep everything of the earlier ones. */
export const STAGES: Record<TerrainStage, { life: number; towns: number; plants: number; roads: boolean; lights: boolean }> = {
  undiscovered: { life: 0, towns: 0, plants: 0, roads: false, lights: false },
  explored: { life: 0.55, towns: 0.07, plants: 0.2, roads: false, lights: false },
  developing: { life: 0.85, towns: 0.4, plants: 0.75, roads: true, lights: false },
  mastered: { life: 1, towns: 1, plants: 1, roads: true, lights: true },
};

export type RGB = [number, number, number];
export const hex = (h: string): RGB => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16) / 255) as RGB;
export const blend = (a: RGB, b: RGB, t: number): RGB => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];

/** Color of the ground in direction `d` at height `h`. `tint` is the book's own color. */
export function painter(land: Land, rock: readonly string[], tint: RGB) {
  const ground = land.style.ground.map((c) => blend(hex(c), tint, 0.1));
  const bare = rock.map((c) => blend(hex(c), hex(land.style.ground[1]), 0.22));
  const deep = hex(land.style.deep);
  const top = land.style.land.height;
  const ramp = (colors: RGB[], t: number): RGB => {
    const x = Math.max(0, Math.min(2.999, t * 3));
    const i = Math.floor(x);
    return blend(colors[i], colors[i + 1], smooth(0.2, 0.8, x - i));
  };
  return (d: V3, h: number, life: number): RGB => {
    const g = land.grain(d);
    const t = (h - land.sea) / (top * 0.95);
    const alive = t < 0 ? blend(ground[0], deep, Math.min(1, -t * 2.5)) : ramp(ground, t + g * 0.13);
    const c = life < 1 ? land.crater(d) : 0;
    const r = ramp(bare, 0.35 + t * 0.35 + g * 0.2);
    const shade = 1 + c * 0.32;
    const dead: RGB = [r[0] * shade, r[1] * shade, r[2] * shade];
    // New life starts in the lowlands and climbs.
    const here = life <= 0 ? 0 : life >= 1 ? 1 : smooth(-0.25, 0.25, life * 1.3 - Math.max(0, t) * 0.8 - 0.15 + g * 0.3);
    const v = 1 + g * 0.1;
    const out = blend(dead, alive, here);
    return [out[0] * v, out[1] * v, out[2] * v];
  };
}
