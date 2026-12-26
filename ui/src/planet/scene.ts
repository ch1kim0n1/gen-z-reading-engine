// Draws one world with Three.js. React owns the page around it; nothing here
// causes a React render. One renderer exists while a world is open, and
// `dispose` gives everything back.

import * as THREE from "three";
import { mergeGeometries, mergeVertices } from "three/examples/jsm/utils/BufferGeometryUtils.js";
import type { LandmarkKind, PlanetConnection, PlanetDetail, TerrainStage } from "../api";
import { FAMILIES, ROCK } from "./families";
import { angle, dot, direction, type Land, LANDMARKS, makeLand, painter, type RGB, SITE, STAGES, step, unit, type V3 } from "./geometry";
import { house, Kit, landmark, plant } from "./landmarks";
import { IN_ORBIT, RELATIONS } from "./links";
import { layered, noise, stream } from "./seed";

export type Quality = "standard" | "low";
export type View = { yaw: number; pitch: number; zoom: number };
/** What the reader saw last time, to grow from. */
export type Seen = { stage: TerrainStage; built: LandmarkKind[] };
export type Target = { landmark: LandmarkKind } | { world: string };

export type World = {
  select: (t: Target | null, turn: boolean) => void;
  turnBy: (yaw: number, pitch: number) => void;
  zoomBy: (f: number) => void;
  reset: () => void;
  view: () => View;
  dispose: () => void;
};

const DETAIL = {
  standard: { land: 40, sea: 26, houses: 240, plants: 400, clouds: 256, ratio: 1.5 },
  low: { land: 24, sea: 16, houses: 110, plants: 150, clouds: 128, ratio: 1 },
};
/** Landmark units to planet radii. */
const SCALE = 0.15;
const FOV = 35;
const NEAR = 2.7;
const FAR = 9;
const START = 5.3;
const MAX_PITCH = 1.35;
const GROW_MS = 1900;
const clamp = (x: number, a: number, b: number) => Math.max(a, Math.min(b, x));
const ease = (t: number) => 1 - (1 - t) ** 3;
const vec = (d: V3, r = 1) => new THREE.Vector3(d[0] * r, d[1] * r, d[2] * r);

/** Stands a thing upright on the ground at `d`, its front to the south. */
function stand(d: V3): THREE.Quaternion {
  const up = vec(d);
  const south = new THREE.Vector3(0, -1, 0).addScaledVector(up, d[1]);
  if (south.lengthSq() < 1e-6) south.set(0, 0, 1);
  south.normalize();
  return new THREE.Quaternion().setFromRotationMatrix(new THREE.Matrix4().makeBasis(up.clone().cross(south), up, south));
}

/** The turn that brings `d` to the front, a little above the middle so its front shows. */
export function facing(d: V3): { yaw: number; pitch: number } {
  return { yaw: Math.atan2(-d[0], d[2]), pitch: clamp(Math.atan2(d[1], Math.hypot(d[0], d[2])) - 0.6, -MAX_PITCH, MAX_PITCH) };
}

/** Air around the world: bright at the edge, brighter toward the sun. */
function air(color: string): THREE.ShaderMaterial {
  return new THREE.ShaderMaterial({
    uniforms: { tint: { value: new THREE.Color(color) }, sun: { value: new THREE.Vector3(-2.6, 2, 2.6).normalize() }, power: { value: 1 } },
    vertexShader: `
      varying vec3 at; varying vec3 middle;
      void main() {
        middle = (modelViewMatrix * vec4(0.0, 0.0, 0.0, 1.0)).xyz;
        vec4 p = modelViewMatrix * vec4(position, 1.0);
        at = p.xyz;
        gl_Position = projectionMatrix * p;
      }`,
    fragmentShader: `
      uniform vec3 tint; uniform vec3 sun; uniform float power;
      varying vec3 at; varying vec3 middle;
      void main() {
        vec3 ray = normalize(at);
        vec3 nearest = ray * dot(middle, ray) - middle;
        float b = length(nearest);
        float lit = 0.22 + 0.78 * smoothstep(-0.55, 0.75, dot(normalize(nearest + ray * -0.35), sun));
        float inside = pow(min(b, 1.0), 7.0) * 0.5;
        float outside = pow(clamp(1.0 - (b - 1.0) / 0.2, 0.0, 1.0), 2.6) * 0.62;
        gl_FragColor = vec4(tint * (b < 1.0 ? inside : outside) * lit * power, 1.0);
      }`,
    transparent: true,
    depthWrite: false,
    // Adds light and leaves the canvas as see-through as it was: the page's own sky is behind it.
    blending: THREE.CustomBlending,
    blendSrc: THREE.OneFactor,
    blendDst: THREE.OneFactor,
    blendSrcAlpha: THREE.ZeroFactor,
    blendDstAlpha: THREE.OneFactor,
  });
}

function cloudMap(seed: string, width: number): THREE.DataTexture {
  const n = noise(seed, "clouds");
  const height = width / 2;
  const data = new Uint8Array(width * height * 4);
  for (let y = 0; y < height; y++) {
    const lat = (y / (height - 1) - 0.5) * Math.PI;
    for (let x = 0; x < width; x++) {
      const lon = (x / width) * Math.PI * 2;
      const c = Math.cos(lat);
      const v = layered(n, Math.cos(lon) * c * 2.2, Math.sin(lat) * 4.2, Math.sin(lon) * c * 2.2, 4);
      data.set([255, 255, 255, clamp((v - 0.2) * 3.2, 0, 1) * 225], (y * width + x) * 4);
    }
  }
  const t = new THREE.DataTexture(data, width, height);
  t.wrapS = THREE.RepeatWrapping;
  t.magFilter = t.minFilter = THREE.LinearFilter;
  t.needsUpdate = true;
  return t;
}

/** Where town houses and plants stand. The list never changes; a stage shows its first part. */
function places(land: Land, seed: string, houses: number, plants: number) {
  const dry = (d: V3, over: number) => land.height(d) > land.sea + over;
  const free = (d: V3, by: number) => land.sites.every((s) => angle(s, d) > by);
  const r = stream(seed, "towns");
  const towns: { d: V3; turn: number; w: number; h: number; tone: number }[] = [];
  for (let i = 0; i < houses; i++) {
    const far = r() ** 1.6;
    const d = step(land.sites[i % 6], r() * Math.PI * 2, SITE * 1.08 + far * 0.15);
    const [turn, a, b, tone] = [r() * Math.PI, r(), r(), r()];
    if (!dry(d, 0.003) || !free(d, SITE * 0.98)) continue;
    const w = 0.015 + a * 0.013;
    towns.push({ d, turn, w, h: w * (0.7 + (1 - far) * b * land.style.tall), tone });
  }
  const g = stream(seed, "plants");
  const green: { d: V3; turn: number; s: number }[] = [];
  for (let i = 0; i < plants * 6 && green.length < plants; i++) {
    const d = direction(g);
    const [turn, s] = [g() * Math.PI, 0.022 + g() * 0.02];
    if (dry(d, 0.005) && free(d, SITE * 0.95) && land.grain(d) > 0.1) green.push({ d, turn, s });
  }
  return { towns, green };
}

/** Roads between the landmarks, laid on the ground and bridged over water. */
function roads(land: Land, seed: string): THREE.BufferGeometry {
  const r = stream(seed, "roads");
  const points: number[] = [];
  for (const [a, b] of [[0, 1], [1, 3], [3, 4], [4, 0], [2, 1], [5, 4]]) {
    const [from, to] = [land.sites[a], land.sites[b]];
    const whole = angle(from, to);
    const bow = (r() - 0.5) * 0.35;
    const line: V3[] = [];
    for (let i = 0; i <= 56; i++) {
      const t = 0.13 / whole + (i / 56) * (1 - 0.26 / whole);
      const [p, q] = [Math.sin((1 - t) * whole), Math.sin(t * whole)];
      const mid = unit([from[0] * p + to[0] * q, from[1] * p + to[1] * q, from[2] * p + to[2] * q]);
      const side = unit([from[1] * to[2] - from[2] * to[1], from[2] * to[0] - from[0] * to[2], from[0] * to[1] - from[1] * to[0]]);
      const off = Math.sin(t * Math.PI) * bow + Math.sin(t * Math.PI * 4) * 0.02;
      line.push(unit([mid[0] + side[0] * off, mid[1] + side[1] * off, mid[2] + side[2] * off]));
    }
    const edge = line.map((d, i) => {
      const n = vec(line[Math.min(i + 1, 56)]).sub(vec(line[Math.max(i - 1, 0)])).cross(vec(d)).normalize().multiplyScalar(0.0065);
      const at = vec(d, 1 + Math.max(land.height(d), land.sea) + 0.0045);
      return [at.clone().add(n), at.sub(n)];
    });
    for (let i = 0; i < 56; i++) {
      const [[a1, a2], [b1, b2]] = [edge[i], edge[i + 1]];
      for (const p of [a1, a2, b1, b1, a2, b2]) points.push(p.x, p.y, p.z);
    }
  }
  return new THREE.BufferGeometry().setAttribute("position", new THREE.BufferAttribute(Float32Array.from(points), 3));
}

/** The line from the world to a related one: whole, dashed or dotted by relation. */
function tie(from: THREE.Vector3, to: THREE.Vector3, c: PlanetConnection): THREE.BufferGeometry {
  const { line, arrow } = RELATIONS[c.relation];
  const mid = from.clone().add(to).multiplyScalar(0.5);
  mid.addScaledVector(new THREE.Vector3(-(to.y - from.y), to.x - from.x, 0), 0.22);
  const curve = new THREE.QuadraticBezierCurve3(from, mid, to);
  const parts: THREE.BufferGeometry[] = [];
  const tube = (a: number, b: number, r: number) => {
    const pts = Array.from({ length: 7 }, (_, i) => curve.getPoint(a + ((b - a) * i) / 6));
    parts.push(new THREE.TubeGeometry(new THREE.CatmullRomCurve3(pts), 10, r, 6).toNonIndexed());
  };
  if (line === "solid") tube(0, 1, 0.0075);
  if (line === "dashed") for (let i = 0; i < 6; i++) tube(i / 6, i / 6 + 0.1, 0.0085);
  if (line === "dotted" || line === "thin") {
    const n = line === "thin" ? 16 : 11;
    for (let i = 0; i < n; i++) {
      const p = curve.getPoint((i + 0.5) / n);
      parts.push(new THREE.SphereGeometry(line === "thin" ? 0.0055 : 0.0125, 6, 5).translate(p.x, p.y, p.z).toNonIndexed());
    }
  }
  if (arrow) {
    const t = c.outgoing ? 0.86 : 0.14;
    const way = curve.getTangent(t).multiplyScalar(c.outgoing ? 1 : -1);
    const p = curve.getPoint(t);
    const turn = new THREE.Quaternion().setFromUnitVectors(new THREE.Vector3(0, 1, 0), way);
    parts.push(new THREE.ConeGeometry(0.034, 0.085, 10).applyQuaternion(turn).translate(p.x, p.y, p.z).toNonIndexed());
  }
  const out = mergeGeometries(parts);
  parts.forEach((p) => p.dispose());
  return out;
}

export function createWorld(
  canvas: HTMLCanvasElement,
  o: {
    detail: PlanetDetail;
    hue: number;
    quality: Quality;
    /** Movement allowed. Asked again every time, so a changed setting counts at once. */
    moves: () => boolean;
    view: View | null;
    before: Seen | null;
    labels: Map<string, HTMLElement>;
    onPick: (t: Target | null) => void;
    onTouched: () => void;
    onLost: () => void;
    onSlow: () => void;
  },
): World {
  const { detail, quality } = o;
  const q = DETAIL[quality];
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true, powerPreference: "default" });
  renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, q.ratio));
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = 1.18;

  const land = makeLand(detail.seed, detail.family);
  const style = land.style;
  const tintColor = new THREE.Color().setHSL(o.hue / 360, 0.5, 0.5);
  const paint = painter(land, ROCK, [tintColor.r, tintColor.g, tintColor.b] as RGB);

  const scene = new THREE.Scene();
  const camera = new THREE.PerspectiveCamera(FOV, 1, 0.1, 30);
  const globe = new THREE.Group();
  scene.add(globe);
  const key = new THREE.DirectionalLight("#fff3e2", 3.1);
  key.position.set(-2.6, 2, 2.6);
  const back = new THREE.DirectionalLight(style.sky, 1.1);
  back.position.set(3, 0.4, -2.2);
  scene.add(key, back, new THREE.HemisphereLight(style.sky, "#1a1c30", 0.75));

  // ---- the ground
  const ball = new THREE.IcosahedronGeometry(1, q.land);
  ball.deleteAttribute("uv");
  ball.deleteAttribute("normal");
  const ground = mergeVertices(ball, 1e-5);
  ball.dispose();
  const spots = ground.getAttribute("position") as THREE.BufferAttribute;
  const dirs: V3[] = [];
  const heights = new Float32Array(spots.count);
  const pits = new Float32Array(spots.count);
  for (let i = 0; i < spots.count; i++) {
    const d = unit([spots.getX(i), spots.getY(i), spots.getZ(i)]);
    dirs.push(d);
    heights[i] = land.height(d);
    const near = Math.max(...land.sites.map((s) => dot(s, d)));
    pits[i] = near > Math.cos(SITE * 1.2) ? 0 : land.crater(d) * 0.013;
  }
  ground.setAttribute("color", new THREE.BufferAttribute(new Float32Array(spots.count * 3), 3));
  const shades = ground.getAttribute("color") as THREE.BufferAttribute;
  const srgb = new THREE.Color();
  const showLife = (life: number) => {
    for (let i = 0; i < dirs.length; i++) {
      const r = 1 + heights[i] + pits[i] * (1 - life);
      spots.setXYZ(i, dirs[i][0] * r, dirs[i][1] * r, dirs[i][2] * r);
      const c = paint(dirs[i], heights[i], life);
      srgb.setRGB(c[0], c[1], c[2], THREE.SRGBColorSpace);
      shades.setXYZ(i, srgb.r, srgb.g, srgb.b);
    }
    spots.needsUpdate = shades.needsUpdate = true;
    ground.computeVertexNormals();
  };
  const facets = style.land.cut === "facets";
  globe.add(new THREE.Mesh(ground, new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.92, metalness: 0, flatShading: facets })));

  // ---- the water
  const wet = mergeVertices(new THREE.IcosahedronGeometry(1 + land.sea, q.sea).deleteAttribute("uv").deleteAttribute("normal"), 1e-5);
  wet.computeVertexNormals();
  {
    const p = wet.getAttribute("position");
    const colors = new Float32Array(p.count * 3);
    const [shore, deep] = [new THREE.Color(style.sea), new THREE.Color(style.deep)];
    for (let i = 0; i < p.count; i++) {
      const depth = land.sea - land.height(unit([p.getX(i), p.getY(i), p.getZ(i)]));
      shore.clone().lerp(deep, clamp(depth / 0.035, 0, 1)).toArray(colors, i * 3);
    }
    wet.setAttribute("color", new THREE.BufferAttribute(colors, 3));
  }
  const water = new THREE.Mesh(wet, new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.5, metalness: 0.05 }));
  globe.add(water);

  // ---- the air
  const sky = air(style.sky);
  const haze = new THREE.Mesh(new THREE.SphereGeometry(1.22, 48, 32), sky);
  haze.renderOrder = 5;
  scene.add(haze);
  const cloudCover = new THREE.MeshLambertMaterial({ map: cloudMap(detail.seed, q.clouds), emissive: style.sky, emissiveIntensity: 0.12, transparent: true, depthWrite: false });
  const clouds = new THREE.Mesh(new THREE.SphereGeometry(1.095, 48, 32), cloudCover);
  clouds.renderOrder = 3;
  globe.add(clouds);

  // ---- landmarks
  const stone = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.7, metalness: 0.06, flatShading: true });
  const light = new THREE.MeshBasicMaterial({ vertexColors: true, toneMapped: false });
  const built = new Map<LandmarkKind, THREE.Group>();
  const picks: THREE.Mesh[] = [];
  const pickShape = new THREE.SphereGeometry(0.19, 10, 8);
  const sites = new Map(LANDMARKS.map((k, i) => [k, land.sites[i]]));
  for (const { landmark: kind, populated } of detail.inventory) {
    // The library marks the way into the lesson, also before there is one.
    if (!populated && kind !== "library") continue;
    const d = sites.get(kind)!;
    const g = landmark(kind, style, stone, light);
    g.position.copy(vec(d, 1 + land.height(d)));
    g.quaternion.copy(stand(d));
    g.scale.setScalar(SCALE * (kind === "library" ? 1.12 : 1));
    globe.add(g);
    built.set(kind, g);
    const pick = new THREE.Mesh(pickShape);
    pick.visible = false;
    pick.position.copy(vec(d, 1 + land.height(d) + 0.14));
    pick.userData = { landmark: kind };
    globe.add(pick);
    picks.push(pick);
  }

  // ---- towns, plants and roads
  const { towns, green } = places(land, detail.seed, q.houses, q.plants);
  const slot = new THREE.Object3D();
  const town = new THREE.InstancedMesh(house(style), stone, Math.max(1, towns.length));
  const lamps = new THREE.InstancedMesh(new THREE.BoxGeometry(1, 1, 1), new THREE.MeshBasicMaterial({ color: style.glow, toneMapped: false }), Math.max(1, towns.length));
  const upright = (d: V3, turn: number, sunk: number) => {
    slot.position.copy(vec(d, 1 + land.height(d) - sunk));
    slot.quaternion.copy(stand(d)).multiply(new THREE.Quaternion().setFromAxisAngle(new THREE.Vector3(0, 1, 0), turn));
  };
  towns.forEach((t, i) => {
    upright(t.d, t.turn, 0.002);
    slot.scale.set(t.w, t.h, t.w);
    slot.updateMatrix();
    town.setMatrixAt(i, slot.matrix);
    town.setColorAt(i, new THREE.Color(style.wall).lerp(new THREE.Color(t.tone > 0.75 ? style.roof : style.trim), t.tone * 0.55));
    slot.translateY(t.h * 0.52);
    slot.scale.set(t.w * 1.05, t.h * 0.13, t.w * 0.5);
    slot.updateMatrix();
    lamps.setMatrixAt(i, slot.matrix);
  });
  const wood = new THREE.InstancedMesh(plant(style), stone, Math.max(1, green.length));
  green.forEach((t, i) => {
    upright(t.d, t.turn, 0.002);
    slot.scale.setScalar(t.s);
    slot.updateMatrix();
    wood.setMatrixAt(i, slot.matrix);
  });
  const way = new THREE.MeshBasicMaterial({ side: THREE.DoubleSide, transparent: true });
  const paths = new THREE.Mesh(roads(land, detail.seed), way);
  globe.add(town, lamps, wood, paths);

  // ---- orbit
  const orbit = new THREE.Group();
  orbit.rotation.set(0.32, 0, 0.2);
  scene.add(orbit);
  const craft = (big: boolean) => {
    const k = new Kit();
    if (big) k.hoop(0.8, 0.1, style.wall, { rx: Math.PI / 2 }).tube(0.24, 0.24, 0.9, 10, style.trim, { y: -0.45 }).box(1.6, 0.06, 0.1, style.trim, { y: -0.03 }).hoop(0.8, 0.04, style.glow, { rx: Math.PI / 2, y: 0.1 }, Math.PI * 2, true);
    else k.box(0.36, 0.36, 0.5, style.wall, { y: -0.18 });
    for (const x of [-1, 1]) k.box(0.8, 0.03, 0.42, style.roof, { x: x * (big ? 1.55 : 0.72), y: 0 });
    k.add(new THREE.SphereGeometry(0.1, 8, 6), style.glow, { y: big ? 0.6 : 0.26 }, true);
    return k.build(stone, light);
  };
  const flying: { g: THREE.Group; r: number; at: number; speed: number }[] = [];
  const mastered = detail.stage === "mastered";
  if (mastered) for (const [i, at] of [0.9, 3.7].entries()) flying.push({ g: craft(false), r: 1.5 + i * 0.06, at, speed: 0.09 + i * 0.03 });
  if (detail.rich) {
    flying.push({ g: craft(true), r: 1.66, at: 2.2, speed: 0.05 });
    for (const [inner, outer, strength] of [[1.6, 1.665, 0.34], [1.68, 1.72, 0.62], [1.735, 1.742, 0.8]]) {
      const ring = new THREE.Mesh(
        new THREE.RingGeometry(inner, outer, 128),
        new THREE.MeshBasicMaterial({ color: style.sky, transparent: true, opacity: strength, side: THREE.DoubleSide, depthWrite: false }),
      );
      ring.rotation.x = Math.PI / 2;
      orbit.add(ring);
    }
  }
  for (const f of flying) {
    f.g.scale.setScalar(f.r > 1.6 ? 0.062 : 0.05);
    orbit.add(f.g);
  }
  if (detail.review_suggested) {
    // A broken amber band. The page says the same in words.
    const parts = Array.from({ length: 28 }, (_, i) => new THREE.TorusGeometry(1.4, 0.008, 5, 6, 0.13).rotateZ((i / 28) * Math.PI * 2).toNonIndexed());
    const band = new THREE.Mesh(mergeGeometries(parts), new THREE.MeshBasicMaterial({ color: "#f3a83b", toneMapped: false }));
    parts.forEach((p) => p.dispose());
    band.rotation.set(Math.PI / 2 + 0.24, 0.3, 0);
    scene.add(band);
  }

  // ---- related worlds. They keep their place while the globe turns.
  const near = new THREE.Group();
  scene.add(near);
  const related = detail.connections.slice(0, IN_ORBIT).map((c, i) => {
    const a = ([158, 24, 204, -24, 72][i] * Math.PI) / 180;
    const s = FAMILIES[c.family];
    const mesh = new THREE.Mesh(
      new THREE.IcosahedronGeometry(0.1, 4),
      new THREE.MeshStandardMaterial({ color: s.ground[1], emissive: s.sky, emissiveIntensity: 0.16, roughness: 0.8, flatShading: true }),
    );
    if (c.relation === "shared_idea") {
      const ring = new THREE.Mesh(new THREE.TorusGeometry(0.16, 0.008, 6, 40), new THREE.MeshBasicMaterial({ color: RELATIONS.shared_idea.color }));
      ring.rotation.x = 1.2;
      mesh.add(ring);
    }
    const line = new THREE.Mesh(new THREE.BufferGeometry(), new THREE.MeshBasicMaterial({ color: RELATIONS[c.relation].color, toneMapped: false }));
    const pick = new THREE.Mesh(pickShape);
    pick.visible = false;
    pick.userData = { world: c.id };
    mesh.add(pick);
    picks.push(pick);
    near.add(mesh, line);
    return { c, a, mesh, line };
  });

  const marker = new THREE.Mesh(new THREE.TorusGeometry(0.205, 0.006, 6, 64), new THREE.MeshBasicMaterial({ color: "#ffffff", transparent: true, opacity: 0.85, toneMapped: false }));
  marker.visible = false;
  globe.add(marker);

  // ---- growth from what was seen last time
  const now = STAGES[detail.stage];
  const old = o.before ? STAGES[o.before.stage] : now;
  const fresh = [...built].filter(([k]) => o.before && !o.before.built.includes(k));
  const show = (t: number) => {
    const at = (a: number, b: number) => a + (b - a) * t;
    const life = at(old.life, now.life);
    showLife(life);
    water.visible = life > 0;
    water.scale.setScalar(old.life ? 1 : at(0.965, 1));
    sky.uniforms.power.value = 0.16 + life;
    clouds.visible = life > 0;
    cloudCover.opacity = life * 0.7;
    town.count = Math.floor(towns.length * at(old.towns, now.towns));
    wood.count = Math.floor(green.length * at(old.plants, now.plants));
    lamps.count = now.lights ? Math.floor(towns.length * at(old.lights ? 1 : 0, 1)) : 0;
    paths.visible = now.roads;
    way.color.set(now.lights ? style.glow : style.wall).multiplyScalar(now.lights ? 0.75 : 0.8);
    way.opacity = old.roads ? 1 : t;
    for (const [, g] of fresh) {
      const s = Math.max(0.001, t < 1 ? 1 + 2.2 * (t - 1) ** 3 + 1.2 * (t - 1) ** 2 : 1);
      g.scale.setScalar(SCALE * s);
    }
  };
  const grows = !!o.before && (o.before.stage !== detail.stage || fresh.length > 0) && o.moves();
  let grown = grows ? 0 : 1;
  let growFrom = 0;
  show(grown);

  // ---- the camera
  const hello = facing(land.sites[0]);
  const first: View = { ...hello, yaw: hello.yaw + 0.32, zoom: START };
  let view: View = o.view ? { ...o.view } : { ...first };
  let flight: { from: View; to: View; start: number } | null = null;
  let aspect = 1;
  const fit = () => Math.max(1, 1.12 / aspect);
  const place = () => {
    globe.quaternion.setFromEuler(new THREE.Euler(view.pitch, view.yaw, 0));
    camera.position.set(0, 0, view.zoom * fit());
    camera.lookAt(0, 0, 0);
    camera.updateMatrixWorld();
  };
  const go = (to: Partial<View>) => {
    const target = { ...view, ...to };
    // The short way round.
    target.yaw = view.yaw + Math.atan2(Math.sin(target.yaw - view.yaw), Math.cos(target.yaw - view.yaw));
    if (o.moves()) flight = { from: { ...view }, to: target, start: performance.now() };
    else [view, flight] = [target, null];
    ask();
  };
  const by = (change: Partial<View>) => {
    flight = null;
    view = { ...view, ...change };
    view.pitch = clamp(view.pitch, -MAX_PITCH, MAX_PITCH);
    view.zoom = clamp(view.zoom, NEAR, FAR);
    ask();
  };

  const layOut = () => {
    const h = Math.tan((FOV * Math.PI) / 360) * START * fit();
    for (const r of related) {
      const to = new THREE.Vector3(Math.cos(r.a) * Math.min(2.15, h * aspect * 0.8), Math.sin(r.a) * (r.a > 1.2 && r.a < 2 ? 1.42 : 1.62), 0.1);
      r.mesh.position.copy(to);
      r.line.geometry.dispose();
      const from = to.clone().setLength(1.12);
      r.line.geometry = tie(from, to.clone().add(from.clone().sub(to).setLength(0.13)), r.c);
    }
  };

  // ---- labels are page text placed over the canvas
  const spotOf = new THREE.Vector3();
  let picked: Target | null = null;
  const isPicked = (id: string) => !!picked && ("landmark" in picked ? picked.landmark : picked.world) === id;
  const placeLabels = () => {
    const [w, h] = [canvas.clientWidth, canvas.clientHeight];
    const at: { id: string; el: HTMLElement; x: number; y: number; z: number }[] = [];
    for (const [kind, g] of built) {
      const el = o.labels.get(kind);
      if (!el) continue;
      const out = vec(sites.get(kind)!).applyQuaternion(globe.quaternion);
      spotOf.copy(g.position).setLength(g.position.length() + (kind === "broadcast" ? 0.46 : 0.37)).applyQuaternion(globe.quaternion);
      const seen = out.z > 0.12;
      spotOf.project(camera);
      if (seen) at.push({ id: kind, el, x: ((spotOf.x + 1) / 2) * w, y: ((1 - spotOf.y) / 2) * h, z: out.z });
      else el.style.opacity = "0";
    }
    for (const r of related) {
      const el = o.labels.get(r.c.id);
      if (!el) continue;
      spotOf.copy(r.mesh.position).add(new THREE.Vector3(0, -0.17, 0)).project(camera);
      at.push({ id: r.c.id, el, x: ((spotOf.x + 1) / 2) * w, y: ((1 - spotOf.y) / 2) * h, z: 2 });
    }
    // The picked one first, then the nearest; one that would cover another stays hidden.
    at.sort((a, b) => Number(isPicked(b.id)) - Number(isPicked(a.id)) || b.z - a.z);
    const taken: [number, number, number, number][] = [];
    for (const l of at) {
      const half = l.el.offsetWidth / 2 + 4;
      const x = clamp(l.x, half, Math.max(half, w - half));
      const box: [number, number, number, number] = [x - half, l.y - 13, x + half, l.y + 13];
      const clash = taken.some((t) => box[0] < t[2] && box[2] > t[0] && box[1] < t[3] && box[3] > t[1]);
      const off = l.y < 8 || l.y > h - 8;
      l.el.style.opacity = clash || off ? "0" : "1";
      if (clash || off) continue;
      taken.push(box);
      l.el.style.transform = `translate(${x}px, ${l.y}px) translate(-50%, -50%)`;
    }
  };

  // ---- drawing, only when something changed or moves by itself
  let raf = 0;
  let ended = false;
  let drawn = 0;
  let last = 0;
  const times: number[] = [];
  const ambient = () => o.moves() && !document.hidden && (clouds.visible || flying.length > 0);
  const frame = (t: number) => {
    raf = 0;
    if (ended) return;
    const busy = !!flight || grown < 1 || !!hold;
    // Clouds and satellites alone need half the frames.
    if (!busy && drawn && t - drawn < 30 && !dirty) return void (ambient() && (raf = requestAnimationFrame(frame)));
    if (busy && last && t - last < 400) times.push(t - last);
    last = busy ? t : 0;
    if (times.length === 60) {
      const usual = [...times].sort((a, b) => a - b)[30];
      times.length = 0;
      if (usual > 34 && quality === "standard") o.onSlow();
    }
    if (flight) {
      const x = clamp((performance.now() - flight.start) / 650, 0, 1);
      const e = ease(x);
      const { from, to } = flight;
      view = { yaw: from.yaw + (to.yaw - from.yaw) * e, pitch: from.pitch + (to.pitch - from.pitch) * e, zoom: from.zoom + (to.zoom - from.zoom) * e };
      if (x >= 1) flight = null;
    }
    if (grown < 1) {
      growFrom ||= t;
      grown = o.moves() ? clamp((t - growFrom) / GROW_MS, 0, 1) : 1;
      show(grown);
    }
    const time = o.moves() ? t / 1000 : 0;
    clouds.rotation.y = time * 0.012;
    for (const f of flying) {
      const a = f.at + time * f.speed;
      f.g.position.set(Math.cos(a) * f.r, 0, Math.sin(a) * f.r);
      f.g.rotation.y = -a;
    }
    place();
    renderer.render(scene, camera);
    placeLabels();
    // For a check of what a frame costs, without a tool in the page.
    canvas.dataset.calls = String(renderer.info.render.calls);
    canvas.dataset.triangles = String(renderer.info.render.triangles);
    drawn = t;
    dirty = false;
    if (flight || grown < 1 || ambient()) raf = requestAnimationFrame(frame);
  };
  let dirty = true;
  const ask = () => {
    dirty = true;
    if (!raf && !ended) raf = requestAnimationFrame(frame);
  };

  const resize = new ResizeObserver(() => {
    const [w, h] = [canvas.clientWidth, canvas.clientHeight];
    if (!w || !h) return;
    aspect = w / h;
    camera.aspect = aspect;
    camera.updateProjectionMatrix();
    renderer.setSize(w, h, false);
    layOut();
    ask();
  });
  resize.observe(canvas);

  // ---- pointer
  const fingers = new Map<number, { x: number; y: number }>();
  let hold: { x: number; y: number; moved: boolean; spread: number } | null = null;
  const ray = new THREE.Raycaster();
  const under = (e: { clientX: number; clientY: number }): Target | null => {
    const r = canvas.getBoundingClientRect();
    ray.setFromCamera(new THREE.Vector2(((e.clientX - r.left) / r.width) * 2 - 1, 1 - ((e.clientY - r.top) / r.height) * 2), camera);
    scene.updateMatrixWorld();
    for (const hit of ray.intersectObjects(picks, false)) {
      const t = hit.object.userData as Target;
      // One on the far side is behind the ground.
      if ("landmark" in t && vec(sites.get(t.landmark)!).applyQuaternion(globe.quaternion).z < 0.05) continue;
      return t;
    }
    return null;
  };
  const spread = () => {
    const [a, b] = [...fingers.values()];
    return b ? Math.hypot(a.x - b.x, a.y - b.y) : 0;
  };
  const down = (e: PointerEvent) => {
    if (e.button) return;
    fingers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    hold = { x: e.clientX, y: e.clientY, moved: fingers.size > 1, spread: spread() };
  };
  const move = (e: PointerEvent) => {
    // The button was let go outside the world, before the drag was held to it.
    if (hold && e.pointerType === "mouse" && !e.buttons) {
      hold = null;
      fingers.clear();
    }
    if (!hold || !fingers.has(e.pointerId)) {
      canvas.style.cursor = under(e) ? "pointer" : "grab";
      return;
    }
    fingers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (fingers.size > 1) {
      const wide = spread();
      if (hold.spread) by({ zoom: (view.zoom * hold.spread) / wide });
      hold.spread = wide;
      return;
    }
    const [dx, dy] = [e.clientX - hold.x, e.clientY - hold.y];
    if (!hold.moved && Math.abs(dx) + Math.abs(dy) < 5) return;
    if (!hold.moved) {
      hold.moved = true;
      canvas.setPointerCapture(e.pointerId);
      canvas.style.cursor = "grabbing";
      o.onTouched();
    }
    [hold.x, hold.y] = [e.clientX, e.clientY];
    const speed = (0.0052 * view.zoom) / START;
    by({ yaw: view.yaw + dx * speed, pitch: view.pitch + dy * speed });
  };
  const up = (e: PointerEvent) => {
    const was = hold;
    fingers.delete(e.pointerId);
    // The finger still down goes on from where it is.
    const [rest] = fingers.values();
    if (rest) return void (hold = { ...rest, moved: true, spread: spread() });
    hold = null;
    canvas.style.cursor = "grab";
    if (e.type === "pointerup" && was && !was.moved) o.onPick(under(e));
  };
  const wheel = (e: WheelEvent) => {
    e.preventDefault();
    o.onTouched();
    // A pinch on a trackpad arrives as a wheel with ctrl, in smaller steps.
    by({ zoom: view.zoom * Math.exp(clamp(e.deltaY, -120, 120) * (e.ctrlKey ? 0.01 : 0.0016)) });
  };
  const lost = (e: Event) => {
    e.preventDefault();
    o.onLost();
  };
  const wake = () => ask();
  canvas.addEventListener("pointerdown", down);
  canvas.addEventListener("pointermove", move);
  canvas.addEventListener("pointerup", up);
  canvas.addEventListener("pointercancel", up);
  canvas.addEventListener("wheel", wheel, { passive: false });
  canvas.addEventListener("webglcontextlost", lost);
  document.addEventListener("visibilitychange", wake);
  window.addEventListener("motionpref", wake);

  return {
    select(t, turn) {
      picked = t;
      const d = t && "landmark" in t ? sites.get(t.landmark)! : null;
      marker.visible = !!d;
      if (d) {
        marker.position.copy(vec(d, 1 + land.height(d) + 0.012));
        marker.quaternion.copy(stand(d)).multiply(new THREE.Quaternion().setFromAxisAngle(new THREE.Vector3(1, 0, 0), Math.PI / 2));
        if (turn) return go(facing(d));
      }
      ask();
    },
    turnBy: (yaw, pitch) => by({ yaw: view.yaw + yaw, pitch: view.pitch + pitch }),
    zoomBy: (f) => go({ zoom: clamp((flight?.to.zoom ?? view.zoom) * f, NEAR, FAR) }),
    reset: () => go(first),
    view: () => ({ ...(flight?.to ?? view) }),
    dispose() {
      ended = true;
      cancelAnimationFrame(raf);
      resize.disconnect();
      canvas.removeEventListener("pointerdown", down);
      canvas.removeEventListener("pointermove", move);
      canvas.removeEventListener("pointerup", up);
      canvas.removeEventListener("pointercancel", up);
      canvas.removeEventListener("wheel", wheel);
      canvas.removeEventListener("webglcontextlost", lost);
      document.removeEventListener("visibilitychange", wake);
      window.removeEventListener("motionpref", wake);
      scene.traverse((x) => {
        if (!(x instanceof THREE.Mesh)) return;
        x.geometry.dispose();
        if (x instanceof THREE.InstancedMesh) x.dispose();
        for (const m of [x.material].flat() as THREE.Material[]) {
          (m as THREE.MeshLambertMaterial).map?.dispose();
          m.dispose();
        }
      });
      renderer.dispose();
      // Browsers keep only a few contexts; do not wait for this one to be collected.
      renderer.forceContextLoss();
    },
  };
}
