// Everything drawn on a world comes from its seed (crates/desktop/src/planet.rs).
// Each part has its own stream, so a new building never moves a mountain.

export type Rand = () => number;

/** Numbers from 0 up to 1, always the same for one seed and stream. */
export function stream(seed: string, name: string): Rand {
  let a = 2166136261;
  for (const ch of `${seed}/${name}`) a = Math.imul(a ^ ch.charCodeAt(0), 16777619);
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

export type Noise = (x: number, y: number, z: number) => number;

/** Smooth noise from -1 to 1. */
export function noise(seed: string, name: string): Noise {
  const r = stream(seed, name);
  const values = Float32Array.from({ length: 256 }, () => r() * 2 - 1);
  const order = Uint8Array.from({ length: 256 }, (_, i) => i);
  for (let i = 255; i > 0; i--) {
    const j = Math.floor(r() * (i + 1));
    [order[i], order[j]] = [order[j], order[i]];
  }
  const at = (x: number, y: number, z: number) => values[order[(order[(order[x & 255] + y) & 255] + z) & 255]];
  const fade = (t: number) => t * t * t * (t * (t * 6 - 15) + 10);
  const mix = (a: number, b: number, t: number) => a + (b - a) * t;
  return (x, y, z) => {
    const [i, j, k] = [Math.floor(x), Math.floor(y), Math.floor(z)];
    const [u, v, w] = [fade(x - i), fade(y - j), fade(z - k)];
    const side = (dk: number) =>
      mix(mix(at(i, j, k + dk), at(i + 1, j, k + dk), u), mix(at(i, j + 1, k + dk), at(i + 1, j + 1, k + dk), u), v);
    return mix(side(0), side(1), w);
  };
}

/** Several sizes of noise added up, about -1 to 1. */
export function layered(n: Noise, x: number, y: number, z: number, octaves: number): number {
  let sum = 0;
  let size = 1;
  let total = 0;
  for (let o = 0; o < octaves; o++) {
    // Shifted per octave, so their grids do not line up.
    sum += n(x + o * 17.3, y + o * 9.1, z - o * 13.7) * size;
    total += size;
    size *= 0.5;
    x *= 2.03;
    y *= 2.03;
    z *= 2.03;
  }
  return (sum / total) * 1.6;
}
