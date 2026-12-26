// The six buildings, made from simple solids. The outline says what a building
// is; colors, number of sides and roofs come from the family. Everything is
// original geometry made here, with no files to load.

import * as THREE from "three";
import { mergeGeometries } from "three/examples/jsm/utils/BufferGeometryUtils.js";
import type { LandmarkKind } from "../api";
import type { Style } from "./families";

type At = { x?: number; y?: number; z?: number; rx?: number; ry?: number; rz?: number; s?: number };

/** Collects solids and joins them into two meshes: lit stone, and light. */
export class Kit {
  private solid: THREE.BufferGeometry[] = [];
  private light: THREE.BufferGeometry[] = [];

  add(g: THREE.BufferGeometry, color: string, at: At = {}, glows = false) {
    const m = new THREE.Matrix4().compose(
      new THREE.Vector3(at.x ?? 0, at.y ?? 0, at.z ?? 0),
      new THREE.Quaternion().setFromEuler(new THREE.Euler(at.rx ?? 0, at.ry ?? 0, at.rz ?? 0)),
      new THREE.Vector3().setScalar(at.s ?? 1),
    );
    const flat = g.index ? g.toNonIndexed() : g;
    if (flat !== g) g.dispose();
    flat.applyMatrix4(m);
    flat.deleteAttribute("uv");
    const c = new THREE.Color(color);
    const n = flat.getAttribute("position").count;
    const colors = new Float32Array(n * 3);
    for (let i = 0; i < n; i++) c.toArray(colors, i * 3);
    flat.setAttribute("color", new THREE.BufferAttribute(colors, 3));
    (glows ? this.light : this.solid).push(flat);
    return this;
  }
  /** `y` is the foot of a solid, not its middle. */
  tube(low: number, high: number, h: number, sides: number, color: string, at: At = {}, glows = false) {
    return this.add(new THREE.CylinderGeometry(high, low, h, sides), color, { ...at, y: (at.y ?? 0) + h / 2 }, glows);
  }
  box(w: number, h: number, d: number, color: string, at: At = {}, glows = false) {
    return this.add(new THREE.BoxGeometry(w, h, d), color, { ...at, y: (at.y ?? 0) + h / 2 }, glows);
  }
  dome(r: number, sides: number, color: string, at: At = {}, glows = false) {
    return this.add(new THREE.SphereGeometry(r, Math.max(8, sides), 7, 0, Math.PI * 2, 0, Math.PI / 2), color, at, glows);
  }
  hoop(r: number, thick: number, color: string, at: At = {}, arc = Math.PI * 2, glows = false) {
    return this.add(new THREE.TorusGeometry(r, thick, 6, 28, arc), color, at, glows);
  }

  build(stone: THREE.Material, glow: THREE.Material): THREE.Group {
    const group = new THREE.Group();
    for (const [parts, material] of [[this.solid, stone], [this.light, glow]] as const) {
      if (!parts.length) continue;
      group.add(new THREE.Mesh(mergeGeometries(parts), material));
      parts.forEach((p) => p.dispose());
    }
    return group;
  }
}

const TAU = Math.PI * 2;
const around = (n: number, f: (a: number, i: number) => void, from = 0, span = TAU) => {
  for (let i = 0; i < n; i++) f(from + (span * i) / n, i);
};

/** The family's roof over a round or many-sided room. */
function roof(k: Kit, s: Style, r: number, y: number, color = s.roof) {
  if (s.roofShape === "dome") k.dome(r, 24, color, { y });
  else if (s.roofShape === "prism") k.tube(r, 0, r * 1.25, s.sides, color, { y });
  else if (s.roofShape === "gable") {
    k.tube(r * 1.08, r * 1.08, 0.08, 24, s.trim, { y });
    k.tube(r * 1.02, r * 0.12, r * 0.55, 24, color, { y: y + 0.08 });
  } else {
    k.tube(r, r * 0.92, r * 0.16, 24, color, { y });
    k.tube(r * 0.62, r * 0.5, r * 0.22, 24, s.trim, { y: y + r * 0.16 });
  }
}

/** The paved ground every landmark stands on. It goes down into the hill, so no edge floats. */
function base(k: Kit, s: Style, r = 1) {
  const sides = s.roofShape === "gable" ? 4 : s.sides < 6 ? 8 : Math.max(s.sides, 6);
  const turn = { ry: Math.PI / sides };
  k.tube(r * 1.16, r * 1.1, 0.42, sides, s.trim, { ...turn, y: -0.34 });
  k.tube(r, r * 0.96, 0.08, sides, s.wall, { ...turn, y: 0.08 });
}

/** Two posts and a half ring: a doorway that reads from far away. */
function arch(k: Kit, s: Style, w: number, h: number, at: At & { a: number; r: number }) {
  const [x, z] = [Math.sin(at.a) * at.r, Math.cos(at.a) * at.r];
  const y = at.y ?? 0.16;
  const side = [Math.cos(at.a) * w, -Math.sin(at.a) * w];
  for (const p of [-1, 1]) k.box(0.07, h, 0.09, s.wall, { x: x + side[0] * p, z: z + side[1] * p, y, ry: at.a });
  k.hoop(w, 0.045, s.trim, { x, z, y: y + h, ry: at.a }, Math.PI);
}

const BUILD: Record<LandmarkKind, (k: Kit, s: Style) => void> = {
  // A round temple of books around a tall lit core.
  library(k, s) {
    base(k, s, 1.02);
    k.tube(0.74, 0.74, 0.1, 32, s.trim, { y: 0.16 });
    around(12, (a) => k.tube(0.055, 0.045, 0.62, 8, s.wall, { x: Math.sin(a) * 0.68, z: Math.cos(a) * 0.68, y: 0.26 }), Math.PI / 12);
    k.tube(0.78, 0.78, 0.1, 32, s.wall, { y: 0.88 });
    // Shelves behind the columns.
    around(8, (a, i) => k.box(0.3, 0.5, 0.05, i % 2 ? s.roof : s.trim, { x: Math.sin(a) * 0.44, z: Math.cos(a) * 0.44, y: 0.26, ry: a }));
    k.tube(0.62, 0.5, 0.12, 32, s.trim, { y: 0.98 });
    roof(k, s, 0.46, 1.1);
    k.tube(0.13, 0.13, 1.72, 12, s.glow, { y: 0.2 }, true);
    k.tube(0.17, 0, 0.36, 8, s.glow, { y: 1.92 }, true);
    arch(k, s, 0.2, 0.42, { a: 0, r: 0.9 });
    for (const x of [-0.42, 0.42]) {
      // Two open books at the gate.
      k.box(0.2, 0.04, 0.24, s.wall, { x: x - 0.09, z: 0.98, y: 0.3, rz: 0.35 });
      k.box(0.2, 0.04, 0.24, s.wall, { x: x + 0.09, z: 0.98, y: 0.3, rz: -0.35 });
      k.tube(0.05, 0.04, 0.16, 8, s.trim, { x, z: 0.98, y: 0.14 });
    }
  },
  // A dome with an open slit, and the telescope looking out of it.
  observatory(k, s) {
    base(k, s, 0.96);
    k.tube(0.6, 0.56, 0.5, Math.max(12, s.sides * 2), s.wall, { y: 0.16 });
    k.tube(0.64, 0.64, 0.08, 28, s.trim, { y: 0.64 });
    around(8, (a) => k.box(0.09, 0.2, 0.03, s.glow, { x: Math.sin(a) * 0.585, z: Math.cos(a) * 0.585, y: 0.32, ry: a }, true), 0.2);
    // The dome in two halves, with the opening between them.
    const half = (from: number) => new THREE.SphereGeometry(0.58, 22, 9, from, Math.PI - 0.5, 0, Math.PI / 2);
    k.add(half(0.25), s.roof, { y: 0.72 });
    k.add(half(Math.PI + 0.25), s.roof, { y: 0.72 });
    k.add(new THREE.SphereGeometry(0.5, 18, 8, 0, TAU, 0, Math.PI / 2), s.trim, { y: 0.72 });
    k.add(new THREE.CylinderGeometry(0.13, 0.1, 1.05, 14), s.wall, { x: 0.36, y: 1.22, rz: -0.75 });
    k.add(new THREE.CylinderGeometry(0.16, 0.16, 0.1, 14), s.trim, { x: 0.71, y: 1.6, rz: -0.75 });
    k.add(new THREE.CylinderGeometry(0.12, 0.12, 0.03, 14), s.glow, { x: 0.755, y: 1.65, rz: -0.75 }, true);
    // A small ring sphere beside it.
    k.tube(0.08, 0.06, 0.3, 8, s.trim, { x: -0.74, z: 0.42, y: 0.16 });
    for (const r of [0, 1, 2]) k.hoop(0.17, 0.016, s.glow, { x: -0.74, z: 0.42, y: 0.62, rx: r, ry: r * 1.1 }, TAU, true);
  },
  // An open ring court with a marked floor and pillars to climb.
  training(k, s) {
    base(k, s, 1.04);
    k.tube(0.94, 0.94, 0.2, 32, s.wall, { y: 0.14 });
    k.tube(0.76, 0.76, 0.06, 32, s.trim, { y: 0.32 });
    k.hoop(0.58, 0.025, s.glow, { y: 0.39, rx: Math.PI / 2 }, TAU, true);
    k.hoop(0.3, 0.02, s.glow, { y: 0.39, rx: Math.PI / 2 }, TAU, true);
    around(10, (a) => {
      k.box(0.1, 0.5, 0.1, s.wall, { x: Math.sin(a) * 0.85, z: Math.cos(a) * 0.85, y: 0.3, ry: a });
      k.box(0.13, 0.05, 0.13, s.roof, { x: Math.sin(a) * 0.85, z: Math.cos(a) * 0.85, y: 0.8, ry: a });
    });
    // Steps of rising height: practice.
    [0.22, 0.42, 0.64].forEach((h, i) => k.tube(0.13, 0.13, h, Math.max(6, s.sides), i === 2 ? s.roof : s.trim, { x: (i - 1) * 0.3, z: -0.08, y: 0.36 }));
    k.add(new THREE.OctahedronGeometry(0.12), s.glow, { x: 0.3, z: -0.08, y: 1.2 }, true);
    for (const a of [Math.PI / 4, -Math.PI / 4]) {
      k.tube(0.022, 0.018, 1.2, 6, s.trim, { x: Math.sin(a) * 0.98, z: Math.cos(a) * 0.98, y: 0.1 });
      k.box(0.26, 0.17, 0.02, s.roof, { x: Math.sin(a) * 0.98 + 0.13, z: Math.cos(a) * 0.98, y: 1.1 });
    }
  },
  // Rows of seats before a bright stage.
  theater(k, s) {
    base(k, s, 1.04);
    [0.92, 0.74, 0.56].forEach((r, i) => {
      const h = 0.46 - i * 0.14;
      const row = new THREE.CylinderGeometry(r, r, h, 30, 1, false, Math.PI * 0.42, Math.PI * 1.16);
      k.add(row, i % 2 ? s.trim : s.wall, { y: 0.14 + h / 2 });
      k.hoop(r - 0.03, 0.022, s.roof, { y: 0.15 + h, rx: Math.PI / 2, rz: Math.PI * 0.92 }, Math.PI * 1.16);
    });
    // The stage front is a frame of panels, like a comic page.
    k.box(1.24, 0.14, 0.44, s.trim, { z: 0.52, y: 0.14 });
    k.box(1.16, 0.86, 0.08, s.wall, { z: 0.74, y: 0.26 });
    for (const face of [0.692, 0.788]) {
      k.box(0.46, 0.32, 0.02, s.glow, { x: -0.27, z: face, y: 0.7 }, true);
      k.box(0.46, 0.32, 0.02, s.glow, { x: 0.27, z: face, y: 0.34 }, true);
      k.box(0.46, 0.32, 0.02, s.roof, { x: 0.27, z: face, y: 0.7 });
      k.box(0.46, 0.32, 0.02, s.roof, { x: -0.27, z: face, y: 0.34 });
    }
    if (s.roofShape === "gable" || s.roofShape === "prism") k.add(new THREE.CylinderGeometry(0.66, 0.66, 0.14, 3), s.roof, { z: 0.74, y: 1.26, rx: -Math.PI / 2, s: 0.75 });
    else k.hoop(0.58, 0.05, s.roof, { z: 0.74, y: 1.1 }, Math.PI);
    around(7, (_, i) => k.add(new THREE.SphereGeometry(0.035, 8, 6), s.glow, { x: (i - 3) * 0.19, z: 0.82, y: 1.13 }, true));
  },
  // A lattice tower with a dish.
  broadcast(k, s) {
    base(k, s, 0.9);
    k.tube(0.42, 0.38, 0.34, Math.max(6, s.sides), s.wall, { y: 0.16 });
    k.tube(0.44, 0.44, 0.06, Math.max(6, s.sides), s.roof, { y: 0.5 });
    around(4, (a) => {
      const [x, z] = [Math.sin(a) * 0.26, Math.cos(a) * 0.26];
      k.add(new THREE.CylinderGeometry(0.022, 0.034, 1.62, 6), s.trim, { x: x * 0.55, z: z * 0.55, y: 1.34, rx: -Math.cos(a) * 0.14, rz: Math.sin(a) * 0.14 });
    }, Math.PI / 4);
    [0.8, 1.12, 1.44, 1.76].forEach((y, i) => k.hoop(0.235 - i * 0.045, 0.02, s.trim, { y, rx: Math.PI / 2 }));
    k.tube(0.13, 0.1, 0.14, 12, s.wall, { y: 2.02 });
    k.tube(0.02, 0.012, 0.5, 6, s.trim, { y: 2.14 });
    k.add(new THREE.SphereGeometry(0.055, 10, 8), s.glow, { y: 2.66 }, true);
    for (const r of [0.2, 0.31]) k.hoop(r, 0.012, s.glow, { y: 2.44, rx: Math.PI / 2 }, TAU, true);
    // A shallow bowl on an arm.
    const bowl = (r: number) => new THREE.SphereGeometry(r, 22, 6, 0, TAU, 0, 0.95);
    k.tube(0.05, 0.04, 0.52, 8, s.trim, { x: 0.58, z: 0.34, y: 0.16 });
    k.add(bowl(0.42).scale(-1, 1, 1), s.wall, { x: 0.48, z: 0.24, y: 0.7, rz: -2.4 + Math.PI / 2, ry: -0.5 });
    k.add(new THREE.SphereGeometry(0.05, 8, 6), s.glow, { x: 0.8, z: 0.42, y: 1.0 }, true);
  },
  // A stepped vault with a round door.
  archive(k, s) {
    base(k, s, 1);
    [0.8, 0.62, 0.44].forEach((w, i) => k.box(w * 1.6, 0.3, w * 1.25, i % 2 ? s.trim : s.wall, { y: 0.16 + i * 0.3 }));
    roof(k, s, 0.27, 1.06);
    const z = 0.52;
    k.add(new THREE.CylinderGeometry(0.29, 0.29, 0.1, 28), s.trim, { z, y: 0.44, rx: Math.PI / 2 });
    k.add(new THREE.CylinderGeometry(0.22, 0.22, 0.13, 28), s.roof, { z, y: 0.44, rx: Math.PI / 2 });
    k.hoop(0.16, 0.022, s.glow, { z: z + 0.075, y: 0.44 }, TAU, true);
    around(3, (a) => k.box(0.03, 0.3, 0.03, s.glow, { z: z + 0.08, y: 0.29, rz: a }, true), 0, Math.PI);
    for (const x of [-0.46, 0.46])
      for (const y of [0.24, 0.36]) k.box(0.16, 0.05, 0.02, s.glow, { x, y, z: 0.505 }, true);
    for (const x of [-0.72, 0.72]) {
      k.tube(0.07, 0.06, 0.66, 8, s.wall, { x, z: 0.64, y: 0.14 });
      k.add(new THREE.OctahedronGeometry(0.09), s.roof, { x, z: 0.64, y: 0.88 });
    }
  },
};

export function landmark(kind: LandmarkKind, style: Style, stone: THREE.Material, glow: THREE.Material): THREE.Group {
  const kit = new Kit();
  BUILD[kind](kit, style);
  return kit.build(stone, glow);
}

/** One plant of the family, standing on y = 0. */
export function plant(s: Style): THREE.BufferGeometry {
  const k: THREE.BufferGeometry[] = [];
  const put = (g: THREE.BufferGeometry, color: string, y: number) => {
    const flat = g.index ? g.toNonIndexed() : g;
    flat.translate(0, y, 0).deleteAttribute("uv");
    const c = new THREE.Color(color);
    const n = flat.getAttribute("position").count;
    flat.setAttribute("color", new THREE.BufferAttribute(Float32Array.from({ length: n * 3 }, (_, i) => [c.r, c.g, c.b][i % 3]), 3));
    k.push(flat);
  };
  switch (s.plant) {
    case "tree":
      put(new THREE.ConeGeometry(0.42, 0.9, 6), s.plantColor, 0.7);
      put(new THREE.ConeGeometry(0.3, 0.7, 6), s.plantColor, 1.15);
      break;
    case "palm":
      put(new THREE.CylinderGeometry(0.05, 0.07, 0.7, 5), s.trim, 0.35);
      put(new THREE.IcosahedronGeometry(0.4, 0), s.plantColor, 0.85);
      break;
    case "crystal":
      put(new THREE.OctahedronGeometry(0.34).scale(0.7, 1.9, 0.7), s.plantColor, 0.45);
      break;
    case "mast":
      put(new THREE.CylinderGeometry(0.05, 0.1, 0.8, 5), s.plantColor, 0.4);
      put(new THREE.OctahedronGeometry(0.13), s.glow, 0.85);
      break;
    case "column":
      put(new THREE.ConeGeometry(0.24, 1.1, 6), s.plantColor, 0.55);
      break;
    case "stone":
      put(new THREE.BoxGeometry(0.3, 1.1, 0.2), s.plantColor, 0.45);
      break;
  }
  const out = mergeGeometries(k);
  k.forEach((g) => g.dispose());
  return out;
}

/** One town house, a unit wide, standing on y = 0. */
export function house(s: Style): THREE.BufferGeometry {
  const kit = new Kit();
  const [wall, top] = ["#ffffff", s.roof];
  if (s.roofShape === "gable") kit.box(1, 0.75, 1, wall).add(new THREE.ConeGeometry(0.8, 0.45, 4), top, { y: 0.97, ry: Math.PI / 4 });
  else if (s.roofShape === "dome") kit.tube(0.5, 0.5, 0.6, 8, wall).add(new THREE.SphereGeometry(0.5, 8, 3, 0, Math.PI * 2, 0, Math.PI / 2), top, { y: 0.6 });
  else if (s.roofShape === "prism") kit.tube(0.55, 0.45, 0.8, 6, wall).tube(0.45, 0, 0.5, 6, top, { y: 0.8 });
  else kit.box(1, 0.94, 1, wall).box(0.6, 0.08, 0.6, top, { y: 0.94 });
  const group = kit.build(new THREE.MeshBasicMaterial(), new THREE.MeshBasicMaterial());
  return (group.children[0] as THREE.Mesh).geometry;
}
