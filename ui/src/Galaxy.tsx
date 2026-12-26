import { ArrowRight, Minus, Orbit, Telescope, Plus, RefreshCw, Sparkles, X } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { coverHue, Thinking } from "./App";
import { api, bookHue, type Galaxy as GalaxyData, type GalaxyBook, type Planet, type PlanetLink, type Silhouette, type TerrainStage } from "./api";
import { MASTERY_LABEL } from "./Lesson";
import { reducedMotion } from "./Play";

/*
 * The book galaxy. Every book is a spiral galaxy that exists from the moment
 * it is imported. Each mapped chapter is a star system (a sun), placed on a
 * sunflower spiral from the core outward; each completed concept is a planet
 * orbiting its chapter's sun. A mapped concept that is not complete yet is a dark
 * outline on the same orbit, seen only up close and never counted. Zoom decides the detail: from afar you see suns
 * (brighter the more of the chapter is done), closer in their planets fade in,
 * so a 2000-concept book reads as about 30 lights, not 2000 dots. Links between
 * chapters merge into one line between suns. Canvas 2D, one pass per frame;
 * planets are drawn from a cached sprite per color.
 */

const TAU = Math.PI * 2;
/** The app's motion setting, read again when it changes: the loop below asks for every star. */
let REDUCED = reducedMotion();
const DIFFICULTY = ["", "Foundational", "Intermediate", "Advanced"];

type Vec = { x: number; y: number };
type Cam = { x: number; y: number; k: number };

/** Deterministic randomness per book, so a galaxy looks the same every visit. */
function rng(seed: string) {
  let a = 0;
  for (const ch of seed) a = (Math.imul(a ^ ch.charCodeAt(0), 2654435761) + 1) | 0;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
const gauss = (r: () => number) => Math.sqrt(-2 * Math.log(r() + 1e-9)) * Math.cos(TAU * r());

/** Everything needed to draw one galaxy, computed once per data load. */
type Built = {
  book: GalaxyBook;
  center: Vec;
  radius: number;
  hue: number;
  arms: number;
  twist: number;
  spin: number; // direction and speed
  // Stars: distance from the center (0..1), base angle, size, brightness, hue shift.
  stars: Float32Array;
  nebulae: { d: number; a: number; s: number; h: number }[];
  systems: Sys[];
  planets: Pl[];
  /** Mapped, not complete. */
  dims: Orb<Silhouette>[];
};
/** A chapter's star system. `d`/`a`: place in the galaxy (world units), `r`: its outer orbit. */
type Sys = { chapter: number; title: string; concepts: number; lit: number; d: number; a: number; r: number; sun: number; orbits: { r: number; lit: boolean }[] };
/** A planet: orbit radius `or` and start angle `a` around its system's sun. */
type Orb<T> = { p: T; sys: Sys; or: number; a: number; size: number; hue: number; ring: boolean };
type Pl = Orb<Planet>;

const STRIDE = 5;
/** Orbit length per planet, and the distance between orbits (world units). */
const GAP = 13;

function build(data: GalaxyData, tints: Map<string, number>): Built[] {
  // Golden-angle spiral: any number of books spreads evenly with no overlaps.
  const built = data.books.map((book) => {
    const r = rng(book.id);
    const center = { x: 0, y: 0 }; // placed below, once every galaxy's size is known
    const arms = 2 + Math.floor(r() * 3);
    const twist = 2.6 + r() * 1.6;
    const hue = tints.get(book.id) ?? bookHue(book.title);
    const count = Math.round(Math.min(3200, Math.max(1200, 900 + book.pages * 7)));
    const stars = new Float32Array(count * STRIDE);
    for (let s = 0; s < count; s++) {
      const disk = r() < 0.22;
      const d = disk ? Math.sqrt(r()) : Math.pow(r(), 0.7);
      const arm = Math.floor(r() * arms);
      const a = disk ? r() * TAU : (arm / arms) * TAU + d * twist + gauss(r) * (0.32 * (1 - d) + 0.1);
      stars.set([d, a, 0.5 + r() * r() * 2.2, 0.35 + r() * 0.65, (r() - 0.5) * 50], s * STRIDE);
    }
    const nebulae = Array.from({ length: 5 + arms * 2 }, () => {
      const d = 0.2 + r() * 0.7;
      const arm = Math.floor(r() * arms);
      return { d, a: (arm / arms) * TAU + d * twist + gauss(r) * 0.15, s: 0.18 + r() * 0.22, h: (r() - 0.5) * 70 };
    });
    // One system per mapped chapter (and per chapter with planets, for older data).
    const titles = new Map((book.systems ?? []).map((x) => [x.chapter, x]));
    for (const p of book.planets)
      if (!titles.has(p.chapter)) titles.set(p.chapter, { chapter: p.chapter, title: p.chapter_title, concepts: 0 });
    const systems: Sys[] = [...titles.values()]
      .sort((x, y) => x.chapter - y.chapter)
      .map((x) => ({ ...x, lit: 0, d: 0, a: 0, r: 0, sun: 0, orbits: [] }));
    const sysOf = new Map(systems.map((x) => [x.chapter, x]));
    // Planets fill orbits from the sun outward, about one planet per GAP of orbit length.
    // The place is the concept's own, so completing one moves none of the others.
    const place = <T extends Planet | Silhouette>(p: T, lit: boolean): Orb<T> => {
        const sys = sysOf.get(p.chapter)!;
        if (lit) sys.lit++;
        let n = p.concept;
        let or = 16;
        for (let cap = Math.floor((TAU * or) / GAP); n >= cap; cap = Math.floor((TAU * or) / GAP)) {
          n -= cap;
          or += GAP;
        }
        const orbit = sys.orbits.find((o) => o.r === or);
        if (!orbit) sys.orbits.push({ r: or, lit });
        else orbit.lit ||= lit;
        // The last orbit shares out its whole circle.
        const cap = Math.min(Math.floor((TAU * or) / GAP), n + Math.max(1, sys.concepts - p.concept));
        return { p, sys, or, a: (n / cap) * TAU + or * 0.7, size: 1.8 + p.difficulty * 0.55, hue: (hue + p.chapter * 47) % 360, ring: p.difficulty >= 3 };
    };
    const order = (x: Planet | Silhouette, y: Planet | Silhouette) => x.chapter - y.chapter || x.concept - y.concept;
    const planets = [...book.planets].sort(order).map((p) => place(p, true));
    const dims = book.silhouettes.filter((p) => sysOf.has(p.chapter)).sort(order).map((p) => place(p, false));
    for (const x of systems) {
      x.concepts = Math.max(x.concepts, x.lit);
      x.sun = 3 + Math.sqrt(x.concepts) * 1.1;
      x.r = Math.max(x.sun * 2.5, ...x.orbits.map((o) => o.r)) + 8;
    }
    // Sunflower spiral: neighbours sit at least 1.55 steps apart, so a step of
    // 1.5x the largest system keeps every system clear of the others.
    // A small book spreads its few systems over the whole disk instead.
    const base = 240 + Math.min(60, book.pages / 8);
    const step = Math.max(1.5 * Math.max(14, ...systems.map((x) => x.r)), (0.78 * base) / Math.sqrt(systems.length + 0.6));
    const turnBy = r() * TAU;
    systems.forEach((x, i) => {
      x.d = step * Math.sqrt(i + 0.6);
      x.a = turnBy + i * 2.39996;
    });
    const outer = Math.max(0, ...systems.map((x) => x.d + x.r));
    const radius = Math.max(base, outer / 0.9);
    return { book, center, radius, hue, arms, twist, spin: r() < 0.5 ? 1 : -1, stars, nebulae, systems, planets, dims };
  });
  // Galaxies on a golden-angle spiral, spaced for the biggest one; screens are wide, so sideways more.
  const spread = Math.max(820, 1.4 * Math.max(0, ...built.map((g) => g.radius)));
  built.forEach((g, i) => {
    g.center = i === 0 ? { x: 0, y: 0 } : { x: 1.6 * spread * Math.sqrt(i) * Math.cos(i * 2.39996), y: spread * Math.sqrt(i) * Math.sin(i * 2.39996) };
  });
  return built;
}

/** Rotation at a given distance: the core turns faster than the rim. */
const turn = (g: Built, d: number, t: number) => (REDUCED ? 0 : (g.spin * t * 0.018) / (0.35 + d));

/** A system's sun. Systems hold still (stars swirl around them), so the camera never drifts off one. */
function sysPos(g: Built, s: Sys): Vec {
  return { x: g.center.x + Math.cos(s.a) * s.d, y: g.center.y + Math.sin(s.a) * s.d * 0.62 };
}

/** Planets orbit their sun, slowly, the outer ones slower. */
function planetPos(g: Built, pl: Pl | Orb<Silhouette>, t: number): Vec {
  const c = sysPos(g, pl.sys);
  const a = pl.a + (REDUCED ? 0 : (g.spin * t * 0.05 * 16) / pl.or);
  return { x: c.x + Math.cos(a) * pl.or, y: c.y + Math.sin(a) * pl.or * 0.62 };
}

/** How far a system's planets have faded in at zoom `k`: 0 below 70 px on screen, 1 above 130. */
const reveal = (s: Sys, k: number) => Math.max(0, Math.min(1, (s.r * k - 70) / 60));
/** The same for the outlines of concepts not complete yet, which wait until the reader is closer. */
const revealDim = (s: Sys, k: number) => Math.max(0, Math.min(1, (s.r * k - 120) / 80));

/** A planet's sphere and atmosphere, drawn once per color and reused (radius 24 at the center of 160 px).
 *  Land shows from "developing" on, and lights in the shade once the concept was demonstrated. */
const sprites = new Map<string, HTMLCanvasElement>();
function sprite(hue: number, stage: TerrainStage) {
  const h = Math.round(hue) % 360;
  let c = sprites.get(`${h}${stage}`);
  if (c) return c;
  c = document.createElement("canvas");
  c.width = c.height = 160;
  const x = c.getContext("2d")!;
  const atm = x.createRadialGradient(80, 80, 14, 80, 80, 77);
  atm.addColorStop(0, `hsla(${h},95%,65%,0.34)`);
  atm.addColorStop(1, "hsla(0,0%,0%,0)");
  x.fillStyle = atm;
  x.fillRect(0, 0, 160, 160);
  const body = x.createRadialGradient(70, 69, 2, 80, 80, 24);
  body.addColorStop(0, `hsl(${h},90%,82%)`);
  body.addColorStop(0.55, `hsl(${h},70%,50%)`);
  body.addColorStop(1, `hsl(${(h + 20) % 360},70%,16%)`);
  x.fillStyle = body;
  x.beginPath();
  x.arc(80, 80, 24, 0, TAU);
  x.fill();
  if (stage === "developing" || stage === "mastered") {
    x.save();
    x.clip();
    x.fillStyle = `hsla(${(h + 150) % 360},45%,70%,0.4)`;
    for (const [px, py, rx, ry, a] of [[70, 72, 9, 5, 0.5], [88, 84, 8, 5, -0.6], [76, 95, 7, 3, 0.2], [92, 66, 5, 3, 0.9]]) {
      x.beginPath();
      x.ellipse(px, py, rx, ry, a, 0, TAU);
      x.fill();
    }
    x.fillStyle = "rgba(255,226,160,0.95)";
    if (stage === "mastered") for (const [px, py] of [[90, 92], [95, 86], [86, 97], [97, 79], [84, 90], [92, 97]]) x.fillRect(px, py, 1.6, 1.6);
    x.restore();
  }
  sprites.set(`${h}${stage}`, c);
  return c;
}

/** A world nobody has completed: dark rock with a thin lit edge. */
function drawDim(ctx: CanvasRenderingContext2D, P: Vec, r: number, hue: number, show: number, on: boolean) {
  ctx.globalAlpha = show * (on ? 1 : 0.8);
  ctx.fillStyle = `hsl(${hue},14%,${on ? 22 : 14}%)`;
  ctx.beginPath();
  ctx.arc(P.x, P.y, r, 0, TAU);
  ctx.fill();
  if (r > 5) {
    ctx.fillStyle = "rgba(0,0,0,0.3)";
    for (const [x, y, s] of [[-0.3, -0.25, 0.24], [0.35, 0.1, 0.17], [-0.1, 0.45, 0.2], [0.2, -0.5, 0.12]]) {
      ctx.beginPath();
      ctx.arc(P.x + x * r, P.y + y * r, s * r, 0, TAU);
      ctx.fill();
    }
  }
  ctx.strokeStyle = `hsla(${hue},30%,75%,${on ? 0.9 : 0.45})`;
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.arc(P.x, P.y, r, Math.PI * 0.85, Math.PI * 1.75);
  ctx.stroke();
  ctx.globalAlpha = 1;
}

/** Review suggested: a small amber mark beside the world, named in its card and in the legend. */
function reviewMark(ctx: CanvasRenderingContext2D, P: Vec, r: number) {
  const op = ctx.globalCompositeOperation;
  ctx.globalCompositeOperation = "source-over";
  ctx.fillStyle = "#f2b84b";
  ctx.strokeStyle = "#0b0c1d";
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.arc(P.x + r * 0.8, P.y - r * 0.8, Math.max(2, Math.min(4.5, r * 0.3)), 0, TAU);
  ctx.fill();
  ctx.stroke();
  ctx.globalCompositeOperation = op;
}

/** A glow drawn once per colour and stamped after: a gradient per frame cost most of the frame. */
const glows = new Map<string, HTMLCanvasElement>();
function glow(key: string, stops: () => [number, string][]) {
  let c = glows.get(key);
  if (c) return c;
  c = document.createElement("canvas");
  // Soft, so small is enough, and many books keep many of these.
  c.width = c.height = 128;
  const x = c.getContext("2d")!;
  const g = x.createRadialGradient(64, 64, 0, 64, 64, 64);
  for (const [at, colour] of stops()) g.addColorStop(at, colour);
  x.fillStyle = g;
  x.fillRect(0, 0, 128, 128);
  glows.set(key, c);
  return c;
}

const ease = (x: number) => (x < 0.5 ? 4 * x * x * x : 1 - Math.pow(-2 * x + 2, 3) / 2);

type Pick =
  | { kind: "planet"; id: string; at: Vec }
  | { kind: "system"; id: string; at: Vec }
  | { kind: "link"; link: PlanetLink; at: Vec }
  | { kind: "galaxy"; id: string; at: Vec };

/** How the galaxy was left for a planet, to come back to. */
type Place = { cam: Cam; focused: string | null; pick: Pick | null; mapped: boolean; off: ReadonlySet<PlanetLink["kind"]> };
let place: Place | null = null;

export function Galaxy({
  focus,
  restore,
  onExplore,
  onLesson,
  fail,
}: {
  /** Book to fly into on open; omitted = the whole universe. */
  focus?: string;
  /** Open where it was left. */
  restore?: boolean;
  onExplore: (bookId: string, title: string, chapter: number, concept: number) => void;
  onLesson: (bookId: string, chapter: number, concept: number) => void;
  fail: (e: unknown) => void;
}) {
  const [left] = useState(() => (restore ? place : null));
  const [data, setData] = useState<GalaxyData | null>(null);
  const [tints, setTints] = useState<Map<string, number>>(new Map());
  const [focused, setFocused] = useState<string | null>(left ? left.focused : (focus ?? null));
  const [pick, setPick] = useState<Pick | null>(left?.pick ?? null);
  // Outlines of the concepts that are mapped but not complete.
  const [mapped, setMapped] = useState(left?.mapped ?? true);
  const [hover, setHover] = useState<Pick | null>(null);
  const [building, setBuilding] = useState(false);
  const canvas = useRef<HTMLCanvasElement>(null);
  const cam = useRef<Cam>({ x: 0, y: 0, k: 0.08 });
  const flight = useRef<{ from: Cam; to: Cam; start: number; ms: number } | null>(null);
  const hits = useRef<{ planets: { id: string; x: number; y: number; r: number }[]; systems: { id: string; x: number; y: number; r: number }[]; galaxies: { id: string; x: number; y: number; r: number }[]; links: { link: PlanetLink; pts: Vec[] }[] }>({ planets: [], systems: [], galaxies: [], links: [] });
  // Speed of a drag in screen pixels per frame, so the sky glides on after it.
  const glide = useRef({ x: 0, y: 0, at: 0 });
  const hoverRef = useRef<Pick | null>(null);
  const pickRef = useRef<Pick | null>(null);
  hoverRef.current = hover;
  pickRef.current = pick;
  // Planets seen before: new ones are born with a flash the first time.
  const seen = useRef<Set<string>>(new Set(JSON.parse(localStorage.getItem("galaxySeen") ?? "[]")));
  const births = useRef(new Map<string, number>());

  // Kinds of link the reader turned off in the legend.
  const [off, setOff] = useState<ReadonlySet<PlanetLink["kind"]>>(left?.off ?? new Set());
  const links = useMemo(() => (data?.links ?? []).filter((l) => !off.has(l.kind)), [data, off]);
  const load = useCallback(() => api.galaxy().then(setData, fail), [fail]);
  useEffect(() => {
    load();
  }, [load]);
  useEffect(() => {
    const motion = () => void (REDUCED = reducedMotion());
    motion();
    window.addEventListener("motionpref", motion);
    window.addEventListener("history-deleted", load);
    return () => {
      window.removeEventListener("motionpref", motion);
      window.removeEventListener("history-deleted", load);
    };
  }, [load]);
  // Galaxies take the color of their book's cover once it is known.
  useEffect(() => {
    if (!data) return;
    for (const b of data.books)
      coverHue(b.id).then((h) => h !== null && setTints((m) => (m.get(b.id) === h ? m : new Map(m).set(b.id, h))));
  }, [data]);

  const galaxies = useMemo(() => (data ? build(data, tints) : []), [data, tints]);
  const byId = useMemo(() => new Map(galaxies.map((g) => [g.book.id, g])), [galaxies]);
  const planetById = useMemo(() => {
    const m = new Map<string, { g: Built; pl: Pl }>();
    for (const g of galaxies) for (const pl of g.planets) m.set(pl.p.id, { g, pl });
    return m;
  }, [galaxies]);
  const dimById = useMemo(() => {
    const m = new Map<string, { g: Built; pl: Orb<Silhouette> }>();
    for (const g of galaxies) for (const pl of g.dims) m.set(pl.p.id, { g, pl });
    return m;
  }, [galaxies]);
  const systemById = useMemo(() => {
    const m = new Map<string, { g: Built; s: Sys }>();
    for (const g of galaxies) for (const x of g.systems) m.set(`${g.book.id}#${x.chapter}`, { g, s: x });
    return m;
  }, [galaxies]);
  // Links between planets of different chapters in one book, merged per pair of
  // chapters: drawn as one line between suns until both systems are close enough to show planets.
  const chapterLinks = useMemo(() => {
    const m = new Map<string, { g: Built; a: Sys; b: Sys; n: number; ai: boolean }>();
    for (const l of links) {
      const a = planetById.get(l.from);
      const b = planetById.get(l.to);
      if (!a || !b || a.g !== b.g || a.pl.sys === b.pl.sys) continue;
      const [x, y] = a.pl.sys.chapter < b.pl.sys.chapter ? [a.pl.sys, b.pl.sys] : [b.pl.sys, a.pl.sys];
      const key = `${a.g.book.id}#${x.chapter}>${y.chapter}`;
      const e = m.get(key) ?? { g: a.g, a: x, b: y, n: 0, ai: false };
      e.n++;
      e.ai ||= l.kind === "ai";
      m.set(key, e);
    }
    // Each sun keeps its 2 strongest links; the rest show when you point at that sun.
    const all = [...m.values()].sort((x, y) => y.n - x.n);
    const kept = new Map<Sys, number>();
    return all.map((e) => {
      const top = (kept.get(e.a) ?? 0) < 2 || (kept.get(e.b) ?? 0) < 2;
      if (top) {
        kept.set(e.a, (kept.get(e.a) ?? 0) + 1);
        kept.set(e.b, (kept.get(e.b) ?? 0) + 1);
      }
      return { ...e, top };
    });
  }, [links, planetById]);

  const view = () => {
    const c = canvas.current!;
    return { w: c.clientWidth, h: c.clientHeight };
  };
  const fitAll = useCallback((): Cam => {
    if (!galaxies.length) return { x: 0, y: 0, k: 0.5 };
    const xs = galaxies.flatMap((g) => [g.center.x - g.radius, g.center.x + g.radius]);
    const ys = galaxies.flatMap((g) => [g.center.y - g.radius * 0.7, g.center.y + g.radius * 0.7]);
    const { w, h } = view();
    // Leave room for the heading above, and for names and the legend below.
    const k = Math.min(1.1, Math.min((0.85 * w) / (Math.max(...xs) - Math.min(...xs)), Math.max(100, h - 220) / (Math.max(...ys) - Math.min(...ys))));
    return { x: (Math.max(...xs) + Math.min(...xs)) / 2, y: (Math.max(...ys) + Math.min(...ys)) / 2 + 10 / k, k };
  }, [galaxies]);
  const fitGalaxy = (g: Built): Cam => {
    const { w, h } = view();
    return { x: g.center.x, y: g.center.y, k: Math.min(w / (g.radius * 2.5), h / (g.radius * 1.75)) };
  };
  const fitSystem = (g: Built, x: Sys): Cam => {
    const { w, h } = view();
    const c = sysPos(g, x);
    return { x: c.x, y: c.y, k: Math.min(6, (Math.min(w, h * 1.4) * 0.36) / Math.max(x.r, 24)) };
  };
  const fly = (to: Cam, ms = 1400) => {
    glide.current.x = glide.current.y = 0;
    flight.current = { from: { ...cam.current }, to, start: performance.now(), ms: REDUCED ? 1 : ms };
  };

  // First open: start far out and fly to the book, or to the whole universe.
  const opened = useRef(false);
  useEffect(() => {
    if (opened.current || !galaxies.length || !canvas.current) return;
    opened.current = true;
    if (left) {
      cam.current = left.cam;
      return;
    }
    const all = fitAll();
    const g = focused ? byId.get(focused) : null;
    cam.current = { ...all, k: all.k * 0.35 };
    fly(g ? fitGalaxy(g) : all, 1800);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [galaxies]);

  const enter = (id: string) => {
    const g = byId.get(id);
    if (!g) return;
    setFocused(id);
    setPick(null);
    fly(fitGalaxy(g));
  };
  const leave = () => {
    setFocused(null);
    setPick(null);
    fly(fitAll(), 1200);
  };
  const toPlanet = (id: string) => {
    const hit = planetById.get(id) ?? dimById.get(id);
    if (!hit) return;
    setFocused(hit.g.book.id);
    const p = planetPos(hit.g, hit.pl, performance.now() / 1000);
    fly({ x: p.x, y: p.y, k: Math.max(cam.current.k, fitSystem(hit.g, hit.pl.sys).k * 1.4) }, 900);
    setPick({ kind: "planet", id, at: { x: view().w / 2, y: view().h / 2 } });
  };
  const toSystem = (id: string) => {
    const hit = systemById.get(id);
    if (!hit) return;
    setFocused(hit.g.book.id);
    fly(fitSystem(hit.g, hit.s), 1000);
    setPick({ kind: "system", id, at: { x: view().w / 2, y: view().h / 2 } });
  };

  // Fly at the world, then open it. A click or the wheel stops the flight and stays here.
  const leaving = useRef(0);
  useEffect(() => () => clearTimeout(leaving.current), []);
  const explore = (id: string) => {
    const hit = planetById.get(id) ?? dimById.get(id);
    if (!hit) return;
    clearTimeout(leaving.current);
    place = { cam: flight.current?.to ?? cam.current, focused, pick: { kind: "planet", id, at: { x: 0, y: 0 } }, mapped, off };
    const go = () => onExplore(hit.g.book.id, hit.g.book.title, hit.pl.p.chapter, hit.pl.p.concept);
    if (REDUCED) return go();
    const p = planetPos(hit.g, hit.pl, performance.now() / 1000 + 0.45);
    fly({ x: p.x, y: p.y, k: Math.max(cam.current.k * 2.5, 14) }, 450);
    leaving.current = window.setTimeout(go, 450);
  };
  const stay = () => {
    clearTimeout(leaving.current);
    flight.current = null;
  };

  // ------------------------------------------------------------- render loop
  useEffect(() => {
    const c = canvas.current;
    if (!c || !data) return;
    const ctx = c.getContext("2d")!;
    // Distant background stars, in screen space with a little parallax.
    const bgr = rng("background");
    const far = Array.from({ length: 420 }, () => ({ x: bgr(), y: bgr(), s: bgr() * 1.3 + 0.2, a: bgr() * 0.6 + 0.15, p: bgr() * TAU }));
    let raf = 0;
    const frame = (now: number) => {
      const t = REDUCED ? 0 : now / 1000;
      const dpr = window.devicePixelRatio || 1;
      const w = c.clientWidth;
      const h = c.clientHeight;
      if (c.width !== Math.round(w * dpr) || c.height !== Math.round(h * dpr)) {
        c.width = Math.round(w * dpr);
        c.height = Math.round(h * dpr);
      }
      const f = flight.current;
      if (f) {
        // A frame's time can be a little before the flight began.
        const x = Math.max(0, Math.min(1, (now - f.start) / f.ms));
        const e = ease(x);
        // Zoom in log space so the fly-in feels like constant speed.
        const k = Math.exp(Math.log(f.from.k) + (Math.log(f.to.k) - Math.log(f.from.k)) * e);
        cam.current = { x: f.from.x + (f.to.x - f.from.x) * e, y: f.from.y + (f.to.y - f.from.y) * e, k };
        if (x >= 1) flight.current = null;
      }
      const v = glide.current;
      if (!drag.current && !f && (v.x || v.y)) {
        const c = cam.current;
        cam.current = { ...c, x: c.x - v.x / c.k, y: c.y - v.y / c.k };
        v.x *= 0.92;
        v.y *= 0.92;
        if (Math.hypot(v.x, v.y) < 0.3) v.x = v.y = 0;
      }
      const { x: cx, y: cy, k } = cam.current;
      const S = (p: Vec): Vec => ({ x: (p.x - cx) * k + w / 2, y: (p.y - cy) * k + h / 2 });

      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, w, h);
      ctx.globalCompositeOperation = "lighter";
      for (const s of far) {
        const px = (((s.x * w - cx * k * 0.02 * s.s) % w) + w) % w;
        const py = (((s.y * h - cy * k * 0.02 * s.s) % h) + h) % h;
        ctx.fillStyle = `rgba(200,210,255,${s.a * (0.7 + 0.3 * Math.sin(t * 1.3 + s.p))})`;
        ctx.fillRect(px, py, s.s, s.s);
      }

      const hov = hoverRef.current;
      const sel = pickRef.current;
      const lit = (id: string) =>
        (hov?.kind === "planet" && hov.id === id) || (sel?.kind === "planet" && sel.id === id);

      // Bridges between galaxies that share themes: a faint band with a particle stream.
      for (const b of data.bridges) {
        const ga = byId.get(b.a);
        const gb = byId.get(b.b);
        if (!ga || !gb) continue;
        const A = S(ga.center);
        const B = S(gb.center);
        const grad = ctx.createLinearGradient(A.x, A.y, B.x, B.y);
        grad.addColorStop(0, `hsla(${ga.hue},90%,70%,0.16)`);
        grad.addColorStop(1, `hsla(${gb.hue},90%,70%,0.16)`);
        ctx.strokeStyle = grad;
        ctx.globalAlpha = focused ? 0.35 : 1;
        ctx.lineWidth = Math.min(14, Math.max(2, 26 * k));
        ctx.lineCap = "round";
        ctx.beginPath();
        ctx.moveTo(A.x, A.y);
        ctx.lineTo(B.x, B.y);
        ctx.stroke();
        for (let i = 0; i < 14; i++) {
          const u = (t * 0.05 + i / 14) % 1;
          const wob = Math.sin(u * TAU * 3 + i) * 10 * k;
          const nx = -(B.y - A.y);
          const ny = B.x - A.x;
          const len = Math.hypot(nx, ny) || 1;
          ctx.fillStyle = `hsla(${(ga.hue + (gb.hue - ga.hue) * u) | 0},90%,80%,${0.5 * Math.sin(u * Math.PI)})`;
          const s = Math.max(1.2, 3 * k);
          ctx.fillRect(A.x + (B.x - A.x) * u + (nx / len) * wob, A.y + (B.y - A.y) * u + (ny / len) * wob, s, s);
        }
        ctx.globalAlpha = 1;
      }

      const planets: typeof hits.current.planets = [];
      const systems: typeof hits.current.systems = [];
      const gals: typeof hits.current.galaxies = [];
      const font = (px: number, weight = 500) => `${weight} ${px}px -apple-system, 'Segoe UI Variable Text', 'Segoe UI', system-ui, sans-serif`;
      for (const g of galaxies) {
        const C = S(g.center);
        const R = g.radius * k;
        gals.push({ id: g.book.id, x: C.x, y: C.y, r: R });
        if (C.x + R < -50 || C.x - R > w + 50 || C.y + R < -50 || C.y - R > h + 50) continue;
        const dim = focused && focused !== g.book.id ? 0.35 : 1;
        // Nebula clouds along the arms.
        for (const n of g.nebulae) {
          const a = n.a + turn(g, n.d, t);
          const p = { x: C.x + Math.cos(a) * n.d * R, y: C.y + Math.sin(a) * n.d * R * 0.62 };
          const s = n.s * R;
          const hue = Math.round(g.hue + n.h + 360) % 360;
          ctx.globalAlpha = dim;
          ctx.drawImage(glow(`n${hue}`, () => [[0, `hsla(${hue},85%,60%,0.18)`], [1, "hsla(0,0%,0%,0)"]]), p.x - s, p.y - s, s * 2, s * 2);
          ctx.globalAlpha = 1;
        }
        // Stars, thinned when the galaxy is small on screen.
        const step = R < 60 ? 4 : R < 160 ? 2 : 1;
        const st = g.stars;
        for (let i = 0; i < st.length; i += STRIDE * step) {
          const d = st[i];
          const a = st[i + 1] + turn(g, d, t);
          const x = C.x + Math.cos(a) * d * R;
          const y = C.y + Math.sin(a) * d * R * 0.62;
          if (x < -4 || x > w + 4 || y < -4 || y > h + 4) continue;
          const size = Math.max(R < 160 ? 1.1 : 0.8, st[i + 2] * Math.min(1.7, k * 1.5));
          const core = 1 - d;
          const tw = 0.75 + 0.25 * Math.sin(t * 2 + i);
          ctx.fillStyle = `hsla(${(g.hue + st[i + 4] - core * 30 + 360) % 360},${70 - core * 50}%,${70 + core * 25}%,${st[i + 3] * tw * dim})`;
          ctx.fillRect(x, y, size, size);
        }
        // The bright core.
        ctx.save();
        ctx.translate(C.x, C.y);
        ctx.scale(1, 0.62);
        const hue = Math.round(g.hue);
        const bright = glow(`c${hue}`, () => [
          [0, `hsla(${(hue + 30) % 360},60%,97%,0.95)`],
          [0.08, `hsla(${(hue + 25) % 360},80%,85%,0.7)`],
          [0.35, `hsla(${(hue + 15) % 360},85%,65%,0.22)`],
          [1, "hsla(0,0%,0%,0)"],
        ]);
        ctx.globalAlpha = dim;
        ctx.drawImage(bright, -R * 0.5, -R * 0.5, R, R);
        ctx.restore();
        // Galaxy name, in the universe view.
        if (!focused || focused !== g.book.id) {
          ctx.globalCompositeOperation = "source-over";
          ctx.textAlign = "center";
          ctx.font = font(13, 600);
          const ghov = hov?.kind === "galaxy" && hov.id === g.book.id;
          ctx.fillStyle = `rgba(255,255,255,${ghov ? 0.95 : 0.7 * dim})`;
          ctx.fillText(g.book.title.length > 42 ? g.book.title.slice(0, 40) + "…" : g.book.title, C.x, C.y + R * 0.7 + 22);
          ctx.font = font(12);
          ctx.fillStyle = `rgba(255,255,255,${0.45 * dim})`;
          const n = g.book.planets.length;
          ctx.fillText(n ? `${n} planet${n === 1 ? "" : "s"}` : "No planets yet", C.x, C.y + R * 0.7 + 40);
          ctx.globalCompositeOperation = "lighter";
        }
        // Star systems: a sun per chapter, brighter the more of it is done, with a progress ring.
        const inside = focused === g.book.id;
        for (const x of g.systems) {
          const P = S(sysPos(g, x));
          const sr = x.r * k;
          if (P.x + sr < -20 || P.x - sr > w + 20 || P.y + sr < -20 || P.y - sr > h + 20) continue;
          const done = x.concepts ? x.lit / x.concepts : 0;
          const id = `${g.book.id}#${x.chapter}`;
          const on = (hov?.kind === "system" && hov.id === id) || (sel?.kind === "system" && sel.id === id);
          const sun = Math.max(1.5, x.sun * k);
          const hue = Math.round(g.hue);
          const level = Math.round(done * 10) / 10;
          const any = x.lit ? 0.3 : 0;
          const halo = glow(`s${hue},${level},${any}`, () => [
            [0, `hsla(${(hue + 40) % 360},70%,92%,${0.35 + 0.65 * Math.min(1, level + any)})`],
            [0.25, `hsla(${(hue + 30) % 360},90%,70%,${0.12 + 0.4 * level})`],
            [1, "hsla(0,0%,0%,0)"],
          ]);
          ctx.globalAlpha = dim;
          ctx.drawImage(halo, P.x - sun * 4, P.y - sun * 4, sun * 8, sun * 8);
          ctx.globalAlpha = 1;
          if (!inside) continue;
          systems.push({ id, x: P.x, y: P.y, r: Math.max(10, sun * 2.2) });
          const show = reveal(x, k);
          const showDim = mapped ? revealDim(x, k) : 0;
          ctx.globalCompositeOperation = "source-over";
          if (sr > 10) {
            const ring = sun * 1.9 + 3;
            ctx.lineWidth = on ? 2.2 : 1.4;
            ctx.strokeStyle = `rgba(255,255,255,${on ? 0.28 : 0.12})`;
            ctx.beginPath();
            ctx.arc(P.x, P.y, ring, 0, TAU);
            ctx.stroke();
            if (done > 0) {
              ctx.strokeStyle = `hsla(${(g.hue + 30) % 360},90%,72%,${on ? 1 : 0.85})`;
              ctx.beginPath();
              ctx.arc(P.x, P.y, ring, -Math.PI / 2, -Math.PI / 2 + done * TAU);
              ctx.stroke();
            }
          }
          // Orbits, as the planets fade in.
          if (show > 0) {
            ctx.lineWidth = 1;
            for (const o of x.orbits) {
              ctx.strokeStyle = `rgba(255,255,255,${0.08 * (o.lit ? show : showDim)})`;
              ctx.beginPath();
              ctx.ellipse(P.x, P.y, o.r * k, o.r * k * 0.62, 0, 0, TAU);
              ctx.stroke();
            }
          }
          // Chapter name once there is room for it.
          if (sr > 16 || on) {
            ctx.font = font(on ? 12.5 : 12, on ? 600 : 500);
            ctx.textAlign = "center";
            ctx.fillStyle = `rgba(255,255,255,${on ? 0.95 : 0.55})`;
            const name = `${x.chapter + 1}. ${x.title || "Chapter"}`;
            ctx.fillText(name.length > 38 ? name.slice(0, 36) + "…" : name, P.x, P.y + (show > 0 ? x.r * k * 0.62 + 18 : sun * 1.9 + 20));
            if (sr > 26 || on) {
              ctx.font = font(11);
              ctx.fillStyle = "rgba(255,255,255,0.4)";
              ctx.fillText(`${x.lit} of ${x.concepts} done`, P.x, P.y + (show > 0 ? x.r * k * 0.62 + 33 : sun * 1.9 + 35));
            }
          }
          ctx.globalCompositeOperation = "lighter";
        }
      }

      // Links. Between chapters of one book: one line per pair of suns (each sun
      // keeps its 2 strongest). Inside a chapter: planet to planet, once visible.
      const linkHits: typeof hits.current.links = [];
      const near = (x: Sys) => reveal(x, k) > 0.5;
      ctx.lineCap = "round";
      const pointed = [hov, sel].flatMap((p) => (p?.kind === "system" ? [systemById.get(p.id)?.s] : []));
      for (const e of chapterLinks) {
        const on = pointed.includes(e.a) || pointed.includes(e.b);
        if (e.g.book.id !== focused || !(e.top || on)) continue;
        const A = S(sysPos(e.g, e.a));
        const B = S(sysPos(e.g, e.b));
        // Fainter where planets are showing, so the lines don't cut across them.
        const fade = 1 - 0.8 * Math.max(reveal(e.a, k), reveal(e.b, k));
        ctx.strokeStyle = `hsla(${(e.g.hue + 30) % 360},80%,75%,${(on ? 0.7 : Math.min(0.4, 0.1 + e.n * 0.03)) * fade})`;
        ctx.lineWidth = Math.min(6, 1 + Math.log2(1 + e.n));
        ctx.setLineDash(e.ai ? [] : [4, 6]);
        ctx.beginPath();
        ctx.moveTo(A.x, A.y);
        ctx.lineTo(B.x, B.y);
        ctx.stroke();
      }
      ctx.setLineDash([]);
      for (const l of links) {
        const a = planetById.get(l.from);
        const b = planetById.get(l.to);
        if (!a || !b) continue;
        const on =
          (hov?.kind === "link" && hov.link === l) ||
          (sel?.kind === "link" && sel.link === l) ||
          lit(l.from) ||
          lit(l.to);
        // Planet links show inside one visible system, or when one end is picked; between
        // chapters the suns' line stands for them.
        const visible = a.g.book.id === focused && a.pl.sys === b.pl.sys && near(a.pl.sys);
        if (!on && !visible) continue;
        const A = S(planetPos(a.g, a.pl, t));
        const B = S(planetPos(b.g, b.pl, t));
        if (Math.max(A.x, B.x) < 0 || Math.min(A.x, B.x) > w || Math.max(A.y, B.y) < 0 || Math.min(A.y, B.y) > h) continue;
        const mid = { x: (A.x + B.x) / 2, y: (A.y + B.y) / 2 };
        const pivot = a.pl.sys === b.pl.sys ? S(sysPos(a.g, a.pl.sys)) : a.g === b.g ? S(a.g.center) : { x: mid.x, y: mid.y - 80 * k };
        const ctl = { x: mid.x + (pivot.x - mid.x) * 0.35, y: mid.y + (pivot.y - mid.y) * 0.35 };
        ctx.strokeStyle = `hsla(${a.pl.hue},90%,72%,${on ? 0.9 : 0.3})`;
        ctx.lineWidth = on ? 2.4 : 1.1;
        ctx.setLineDash(l.kind === "ai" ? [] : [4, 6]);
        ctx.beginPath();
        ctx.moveTo(A.x, A.y);
        ctx.quadraticCurveTo(ctl.x, ctl.y, B.x, B.y);
        ctx.stroke();
        ctx.setLineDash([]);
        const pts: Vec[] = [];
        for (let i = 0; i <= 16; i++) {
          const u = i / 16;
          pts.push({
            x: (1 - u) * (1 - u) * A.x + 2 * (1 - u) * u * ctl.x + u * u * B.x,
            y: (1 - u) * (1 - u) * A.y + 2 * (1 - u) * u * ctl.y + u * u * B.y,
          });
        }
        linkHits.push({ link: l, pts });
        if (on) {
          const q = pts[Math.round(((t * 0.22 + (l.from.length % 7) / 7) % 1) * 16)];
          ctx.fillStyle = `hsla(${a.pl.hue},100%,90%,0.9)`;
          ctx.beginPath();
          ctx.arc(q.x, q.y, 2.5, 0, TAU);
          ctx.fill();
        }
      }

      // Planets, only in systems close enough to show them (plus a picked one).
      for (const g of galaxies) {
        if (g.book.id !== focused) continue;
        ctx.globalCompositeOperation = "source-over";
        for (const pl of g.dims) {
          const on = lit(pl.p.id);
          const show = on ? 1 : mapped ? revealDim(pl.sys, k) : 0;
          if (show <= 0) continue;
          const P = S(planetPos(g, pl, t));
          if (P.x < -40 || P.x > w + 40 || P.y < -40 || P.y > h + 40) continue;
          const r = Math.max(1.6, pl.size * k) * (on ? 1.3 : 1);
          planets.push({ id: pl.p.id, x: P.x, y: P.y, r: Math.max(5, r * 1.3) });
          drawDim(ctx, P, r, pl.hue, show, on);
          if (pl.p.review_suggested) reviewMark(ctx, P, r);
          if ((GAP * k >= 80 && show >= 1) || on) {
            ctx.font = font(12, on ? 600 : 500);
            ctx.textAlign = "center";
            ctx.fillStyle = `rgba(255,255,255,${on ? 0.95 : 0.42})`;
            ctx.fillText(pl.p.title.length > 34 ? pl.p.title.slice(0, 32) + "…" : pl.p.title, P.x, P.y + r + 15);
          }
        }
        ctx.globalCompositeOperation = "lighter";
        for (const pl of g.planets) {
          const show = lit(pl.p.id) ? 1 : reveal(pl.sys, k);
          if (show <= 0) continue;
          const P = S(planetPos(g, pl, t));
          if (P.x < -40 || P.x > w + 40 || P.y < -40 || P.y > h + 40) continue;
          let born = 1;
          if (!seen.current.has(pl.p.id) && !flight.current) {
            if (!births.current.has(pl.p.id)) births.current.set(pl.p.id, now + Math.min(births.current.size, 40) * 120);
            born = REDUCED ? 1 : Math.max(0.001, Math.min(1, (now - births.current.get(pl.p.id)!) / 1600));
            if (born >= 1) {
              seen.current.add(pl.p.id);
              localStorage.setItem("galaxySeen", JSON.stringify([...seen.current]));
            }
          } else if (!seen.current.has(pl.p.id)) born = 0.001;
          const grow = born < 1 ? 1 - Math.pow(1 - born, 3) : 1;
          const r = Math.max(1.6, pl.size * k) * (lit(pl.p.id) ? 1.3 : 1) * grow;
          planets.push({ id: pl.p.id, x: P.x, y: P.y, r: Math.max(5, r * 1.3) });
          ctx.globalAlpha = show;
          if (born < 1 && born > 0.001) {
            ctx.strokeStyle = `hsla(${pl.hue},100%,85%,${1 - born})`;
            ctx.lineWidth = 2;
            ctx.beginPath();
            ctx.arc(P.x, P.y, r + born * 40, 0, TAU);
            ctx.stroke();
          }
          ctx.globalCompositeOperation = "source-over";
          if (pl.ring) {
            ctx.strokeStyle = `hsla(${(pl.hue + 30) % 360},70%,80%,0.55)`;
            ctx.lineWidth = Math.max(1, r * 0.22);
            ctx.beginPath();
            ctx.ellipse(P.x, P.y, r * 1.9, r * 0.55, -0.35, Math.PI * 0.95, Math.PI * 2.05);
            ctx.stroke();
          }
          const sz = (r / 24) * 160;
          ctx.drawImage(sprite(pl.hue, pl.p.stage), P.x - sz / 2, P.y - sz / 2, sz, sz);
          if (pl.ring) {
            ctx.beginPath();
            ctx.ellipse(P.x, P.y, r * 1.9, r * 0.55, -0.35, Math.PI * 0.05, Math.PI * 0.95);
            ctx.stroke();
          }
          if (pl.p.review_suggested) reviewMark(ctx, P, r);
          // Names only when neighbours are far enough apart for them, or for the planet you point at.
          if ((GAP * k >= 80 && show >= 1) || lit(pl.p.id)) {
            ctx.font = font(12, lit(pl.p.id) ? 600 : 500);
            ctx.textAlign = "center";
            ctx.fillStyle = `rgba(255,255,255,${lit(pl.p.id) ? 0.95 : 0.6})`;
            ctx.fillText(pl.p.title.length > 34 ? pl.p.title.slice(0, 32) + "…" : pl.p.title, P.x, P.y + r + 15);
          }
          ctx.globalAlpha = 1;
          ctx.globalCompositeOperation = "lighter";
        }
      }
      ctx.globalCompositeOperation = "source-over";
      hits.current = { planets, systems, galaxies: gals, links: linkHits };
      raf = requestAnimationFrame(frame);
    };
    raf = requestAnimationFrame(frame);
    return () => cancelAnimationFrame(raf);
  }, [data, links, galaxies, byId, planetById, systemById, chapterLinks, focused, mapped]);

  // ------------------------------------------------------------- input
  const hitTest = (x: number, y: number): Pick | null => {
    const { planets, systems, links, galaxies: gals } = hits.current;
    // Planets and links are only clickable inside the galaxy you flew into.
    const inside = (id: string) => focused !== null && id.startsWith(`${focused}/`);
    for (let i = planets.length - 1; i >= 0; i--) {
      const p = planets[i];
      if (!inside(p.id)) continue;
      if (Math.hypot(p.x - x, p.y - y) <= p.r + 4) return { kind: "planet", id: p.id, at: { x, y } };
    }
    for (const l of links)
      for (let i = 1; i < l.pts.length && (inside(l.link.from) || inside(l.link.to)); i++) {
        const [a, b] = [l.pts[i - 1], l.pts[i]];
        const len = Math.hypot(b.x - a.x, b.y - a.y) || 1;
        const u = Math.max(0, Math.min(1, ((x - a.x) * (b.x - a.x) + (y - a.y) * (b.y - a.y)) / (len * len)));
        if (Math.hypot(a.x + (b.x - a.x) * u - x, a.y + (b.y - a.y) * u - y) < 5) return { kind: "link", link: l.link, at: { x, y } };
      }
    for (const s of systems) if (Math.hypot(s.x - x, s.y - y) <= s.r) return { kind: "system", id: s.id, at: { x, y } };
    for (const g of gals) if (Math.hypot(g.x - x, (g.y - y) / 0.62) <= g.r * 0.9) return { kind: "galaxy", id: g.id, at: { x, y } };
    return null;
  };
  const drag = useRef<{ x: number; y: number; moved: boolean } | null>(null);
  const local = (e: { clientX: number; clientY: number }) => {
    const r = canvas.current!.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  };
  const onDown = (e: React.PointerEvent) => {
    clearTimeout(leaving.current);
    glide.current.x = glide.current.y = 0;
    drag.current = { ...local(e), moved: false };
  };
  const onMove = (e: React.PointerEvent) => {
    const p = local(e);
    const d = drag.current;
    if (d && e.buttons === 1) {
      const dx = p.x - d.x;
      const dy = p.y - d.y;
      if (!d.moved && Math.abs(dx) + Math.abs(dy) < 4) return;
      if (!d.moved) canvas.current!.setPointerCapture(e.pointerId);
      d.moved = true;
      d.x = p.x;
      d.y = p.y;
      flight.current = null;
      glide.current = { x: dx, y: dy, at: e.timeStamp };
      cam.current = { ...cam.current, x: cam.current.x - dx / cam.current.k, y: cam.current.y - dy / cam.current.k };
      return;
    }
    const h = hitTest(p.x, p.y);
    setHover((old) => (old?.kind === h?.kind && (old as { id?: string })?.id === (h as { id?: string })?.id && (old as { link?: PlanetLink })?.link === (h as { link?: PlanetLink })?.link ? old : h));
  };
  const onUp = (e: React.PointerEvent) => {
    const d = drag.current;
    drag.current = null;
    // Held still before letting go means stay here.
    if (REDUCED || e.timeStamp - glide.current.at > 80) glide.current.x = glide.current.y = 0;
    if (d?.moved) return;
    const h = hitTest(local(e).x, local(e).y);
    if (!h) return setPick(null);
    if (h.kind === "galaxy" && h.id !== focused) return enter(h.id);
    if (h.kind === "galaxy") return setPick(h);
    if (h.kind === "system") return toSystem(h.id);
    setPick(h);
  };
  const onWheel = (e: React.WheelEvent) => {
    const p = local(e);
    const { w, h } = view();
    const c = cam.current;
    // A mouse notch and a trackpad's many small steps both zoom by their own size.
    const step = Math.max(-120, Math.min(120, e.deltaMode === 1 ? e.deltaY * 40 : e.deltaY));
    const k = Math.min(6, Math.max(0.02, c.k * Math.exp(-step * 0.0025)));
    // Keep the point under the cursor fixed.
    const wx = (p.x - w / 2) / c.k + c.x;
    const wy = (p.y - h / 2) / c.k + c.y;
    stay();
    glide.current.x = glide.current.y = 0;
    cam.current = { k, x: wx - (p.x - w / 2) / k, y: wy - (p.y - h / 2) / k };
  };
  const zoomBy = (f: number) => fly({ ...cam.current, k: Math.min(6, Math.max(0.02, cam.current.k * f)) }, 350);

  const onKey = (e: React.KeyboardEvent) => {
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    const pan = { ArrowLeft: [-90, 0], ArrowRight: [90, 0], ArrowUp: [0, -90], ArrowDown: [0, 90] }[e.key];
    const to = flight.current?.to ?? cam.current;
    if (pan && e.target !== canvas.current) return;
    if (pan) fly({ ...to, x: to.x + pan[0] / to.k, y: to.y + pan[1] / to.k }, 200);
    else if (e.key === "+" || e.key === "=") zoomBy(1.4);
    else if (e.key === "-") zoomBy(1 / 1.4);
    else if (e.key === "0") focused ? enter(focused) : fly(fitAll(), 900);
    else if (e.key === "Escape" && pick) setPick(null);
    else if (e.key === "Escape" && focused) leave();
    else return;
    e.preventDefault();
    e.stopPropagation();
  };
  // Jump to a book or a concept by typing its name.
  const [find, setFind] = useState("");
  const places = useMemo(
    () =>
      new Map<string, () => void>([
        ...galaxies.map((g): [string, () => void] => [g.book.title, () => enter(g.book.id)]),
        ...galaxies.flatMap((g) =>
          [...g.planets, ...(mapped ? g.dims : [])].map((pl): [string, () => void] => [`${pl.p.title} (${g.book.title})`, () => toPlanet(pl.p.id)]),
        ),
      ]),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [galaxies, mapped],
  );

  const findConnections = async (id: string) => {
    setBuilding(true);
    try {
      await api.bookMap(id, true);
      await load();
    } catch (e) {
      fail(e);
    }
    setBuilding(false);
  };

  if (!data) return <div className="reader-loading">Opening your galaxy…</div>;
  if (building)
    return (
      <Thinking
        title="Connecting the ideas across the book…"
        tip="The AI reads every mapped concept and finds where one idea builds on, causes or contrasts with another. New links appear between your planets."
      />
    );

  const fg = focused ? byId.get(focused) : null;
  const total = galaxies.reduce((n, g) => n + g.planets.length, 0);
  const cursor = hover ? "pointer" : "grab";

  const tip =
    hover?.kind === "planet"
      ? (planetById.get(hover.id) ?? dimById.get(hover.id))?.pl.p.title
      : hover?.kind === "galaxy" && hover.id !== focused
        ? "Click to fly in"
        : hover?.kind === "system"
          ? "Click to see its planets"
          : hover?.kind === "link"
            ? hover.link.why
            : undefined;

  return (
    <div className="galaxy-view" onKeyDown={onKey}>
      <canvas
        ref={canvas}
        className="galaxy-canvas"
        style={{ cursor }}
        aria-label={fg ? `${fg.book.title}: ${fg.planets.length} planets` : `Your universe: ${galaxies.length} galaxies, ${total} planets`}
        onPointerDown={onDown}
        onPointerMove={onMove}
        onPointerUp={onUp}
        onPointerLeave={() => setHover(null)}
        onWheel={onWheel}
        tabIndex={0}
        autoFocus
      />
      {hover && tip && !pick && (
        <div className="galaxy-tip" style={{ left: hover.at.x, top: hover.at.y }} aria-hidden>
          {tip}
        </div>
      )}

      <div className="galaxy-hud">
        <div>
          <span className="eyebrow">{fg ? "Book galaxy" : "Your universe"}</span>
          <h2>{fg ? fg.book.title : `${galaxies.length} galax${galaxies.length === 1 ? "y" : "ies"} · ${total} planet${total === 1 ? "" : "s"}`}</h2>
          <p className="muted">
            {fg
              ? fg.planets.length
                ? `${fg.planets.length} of ${fg.book.concepts || fg.book.mapped || "?"} concepts lit up across ${fg.systems.length} chapter system${fg.systems.length === 1 ? "" : "s"}. Click a sun to see its planets.`
                : "No planets yet. Complete a concept (read it and pass its quiz) and its planet appears here."
              : "Each book is a galaxy and each chapter a star system. Click one to fly in."}
          </p>
          <p className="muted galaxy-keys">Drag to move, scroll to zoom, arrow keys and + - work too{fg ? ", Esc goes back" : ""}.</p>
        </div>
        <div className="galaxy-tools">
          <input
            className="galaxy-find"
            type="search"
            list="galaxy-places"
            placeholder="Find a book or concept"
            aria-label="Find a book or concept"
            value={find}
            onChange={(e) => {
              const go = places.get(e.target.value);
              setFind(go ? "" : e.target.value);
              go?.();
            }}
            onKeyDown={(e) => {
              e.stopPropagation();
              if (e.key !== "Enter" || !find) return;
              const hit = [...places.keys()].find((n) => n.toLowerCase().includes(find.toLowerCase()));
              if (hit) {
                setFind("");
                places.get(hit)!();
              }
            }}
          />
          <datalist id="galaxy-places">
            {[...places.keys()].slice(0, 2000).map((n) => (
              <option key={n} value={n} />
            ))}
          </datalist>
          {fg && (
            <button className="btn" onClick={leave}>
              <Orbit size={14} /> All galaxies
            </button>
          )}
          {fg && fg.book.mapped > 1 && (
            <button className="btn" onClick={() => findConnections(fg.book.id)}>
              {data.links.some((l) => l.kind === "ai" && l.from.startsWith(fg.book.id)) ? <RefreshCw size={13} /> : <Sparkles size={13} />}
              Find connections
            </button>
          )}
          <button className="btn icon-btn" aria-label="Zoom out" onClick={() => zoomBy(1 / 1.4)}>
            <Minus size={15} />
          </button>
          <button className="btn icon-btn" aria-label="Zoom in" onClick={() => zoomBy(1.4)}>
            <Plus size={15} />
          </button>
        </div>
      </div>

      <div className="galaxy-legend">
        {([["ai", "solid", "Linked by the AI"], ["theme", "dashed", "Shared key words"]] as const).map(([kind, line, label]) => (
          <button
            key={kind}
            aria-pressed={!off.has(kind)}
            onClick={() => {
              const next = new Set(off);
              if (!next.delete(kind)) next.add(kind);
              setOff(next);
              setPick((p) => (p?.kind === "link" && p.link.kind === kind ? null : p));
            }}
          >
            <i className={line} /> {label}
          </button>
        ))}
        <button
          aria-pressed={mapped}
          onClick={() => {
            setMapped(!mapped);
            if (mapped) setPick((p) => (p?.kind === "planet" && dimById.has(p.id) ? null : p));
          }}
        >
          <i className="dim" /> Mapped, not complete
        </button>
        <span><i className="ring" /> Advanced concept</span>
        <span><i className="due" /> Review suggested</span>
      </div>

      {/* Keyboard and screen-reader access to the planets drawn on the canvas. */}
      <ul className="sr-only">
        {galaxies.map((g) => (
          <li key={g.book.id}>
            <button onClick={() => enter(g.book.id)}>{g.book.title} galaxy</button>
            <ul>
              {g.systems.map((x) => (
                <li key={x.chapter}>
                  <button onClick={() => toSystem(`${g.book.id}#${x.chapter}`)}>
                    Chapter {x.chapter + 1}: {x.title}, {x.lit} of {x.concepts} done
                  </button>
                  <ul>
                    {g.planets
                      .filter((pl) => pl.sys === x)
                      .map((pl) => (
                        <li key={pl.p.id}>
                          <button onClick={() => toPlanet(pl.p.id)}>{pl.p.title}{pl.p.review_suggested ? ", review suggested" : ""}</button>
                        </li>
                      ))}
                    {/* Only the open book's: a large library has thousands. */}
                    {mapped && g === fg &&
                      g.dims
                        .filter((pl) => pl.sys === x)
                        .map((pl) => (
                          <li key={pl.p.id}>
                            <button onClick={() => toPlanet(pl.p.id)}>{pl.p.title}, mapped, not complete</button>
                          </li>
                        ))}
                  </ul>
                </li>
              ))}
            </ul>
          </li>
        ))}
      </ul>

      <AnimatePresence>
        {pick && (pick.kind !== "planet" || planetById.has(pick.id) || dimById.has(pick.id)) && (
          <motion.div
            key={pick.kind === "link" ? `${pick.link.from}>${pick.link.to}` : pick.id}
            className="galaxy-card glass"
            initial={{ opacity: 0, x: 24 }}
            animate={{ opacity: 1, x: 0 }}
            exit={{ opacity: 0, x: 16 }}
            transition={{ type: "spring", stiffness: 420, damping: 32 }}
            role="dialog"
            aria-label="Details"
          >
            <button className="btn ghost icon-btn galaxy-close" aria-label="Close" onClick={() => setPick(null)}>
              <X size={14} />
            </button>
            {pick.kind === "planet" && planetById.get(pick.id) && (
              <PlanetCard
                hit={planetById.get(pick.id)!}
                links={links.filter((l) => l.from === pick.id || l.to === pick.id)}
                name={(id) => planetById.get(id)?.pl.p.title ?? id}
                onPlanet={toPlanet}
                onExplore={() => explore(pick.id)}
                onLesson={onLesson}
              />
            )}
            {pick.kind === "planet" && dimById.get(pick.id) && (
              <DimCard hit={dimById.get(pick.id)!} onExplore={() => explore(pick.id)} onLesson={onLesson} />
            )}
            {pick.kind === "link" && (
              <LinkCard link={pick.link} a={planetById.get(pick.link.from)} b={planetById.get(pick.link.to)} onPlanet={toPlanet} />
            )}
            {pick.kind === "system" && systemById.get(pick.id) && (
              <SystemCard hit={systemById.get(pick.id)!} onPlanet={toPlanet} onLesson={onLesson} />
            )}
            {pick.kind === "galaxy" && byId.get(pick.id) && (
              <GalaxyCard g={byId.get(pick.id)!} bridges={data.bridges.filter((b) => b.a === pick.id || b.b === pick.id)} name={(id) => byId.get(id)?.book.title ?? id} />
            )}
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}

function PlanetCard({
  hit: { g, pl },
  links,
  name,
  onPlanet,
  onExplore,
  onLesson,
}: {
  hit: { g: Built; pl: Built["planets"][number] };
  onExplore: () => void;
  links: PlanetLink[];
  name: (id: string) => string;
  onPlanet: (id: string) => void;
  onLesson: (bookId: string, chapter: number, concept: number) => void;
}) {
  const p = pl.p;
  const rank = g.planets.indexOf(pl) + 1;
  const score = p.quizzes ? Math.round((p.first_try / p.quizzes) * 100) : null;
  const share = g.book.concepts ? Math.round((g.planets.length / g.book.concepts) * 100) : null;
  return (
    <>
      <div className="gc-head">
        <span className="gc-orb" style={{ background: `radial-gradient(circle at 35% 30%, hsl(${pl.hue} 90% 82%), hsl(${pl.hue} 70% 45%) 60%, hsl(${pl.hue} 70% 15%))` }} />
        <div>
          <div className="eyebrow">Chapter {p.chapter + 1} · {p.chapter_title}</div>
          <h3>{p.title}</h3>
        </div>
      </div>
      <p className="gc-why">{p.why}</p>
      <div className="gc-stats">
        <Stat label="First-try quiz" value={score === null ? "No quiz" : `${score}%`} sub={p.quizzes ? `${p.first_try} of ${p.quizzes}` : undefined} />
        <Stat label="Difficulty" value={DIFFICULTY[p.difficulty] ?? "?"} sub={pl.ring ? "Ringed planet" : undefined} />
        <Stat label="Connections" value={String(links.length)} />
        <Stat label="Your notes" value={String(p.notes)} />
        <Stat label="Questions asked" value={String(p.questions)} />
        <Stat label="Added to lesson" value={String(p.additions)} />
      </div>
      <p className="gc-why">Lesson complete. Mastery: {MASTERY_LABEL[p.mastery].toLowerCase()}.</p>
      <p className="gc-fun">
        Planet {rank} of {g.planets.length} in this galaxy
        {share !== null ? ` · ${share}% of the book explored` : ""}
        {score === 100 ? " · Perfect first try" : ""}
      </p>
      {links.length > 0 && (
        <div className="gc-links">
          {links.slice(0, 5).map((l) => {
            const other = l.from === p.id ? l.to : l.from;
            return (
              <button key={other} className="gc-link" onClick={() => onPlanet(other)}>
                <span>{name(other)}</span>
                <span className="muted">{l.why}</span>
              </button>
            );
          })}
        </div>
      )}
      <CardActions onExplore={onExplore} onLesson={() => onLesson(g.book.id, p.chapter, p.concept)} />
    </>
  );
}

/** A concept that is mapped but not complete. It has no counts, because nothing was counted. */
function DimCard({
  hit: { g, pl },
  onExplore,
  onLesson,
}: {
  hit: { g: Built; pl: Orb<Silhouette> };
  onExplore: () => void;
  onLesson: (bookId: string, chapter: number, concept: number) => void;
}) {
  const p = pl.p;
  return (
    <>
      <div className="gc-head">
        <span className="gc-orb dim" />
        <div>
          <div className="eyebrow">Chapter {p.chapter + 1} · {p.chapter_title}</div>
          <h3>{p.title}</h3>
        </div>
      </div>
      <p className="gc-why">{p.why}</p>
      <div className="gc-stats">
        <Stat label="Lesson" value="Not complete" />
        <Stat label="Mastery" value={MASTERY_LABEL[p.mastery]} />
        <Stat label="Difficulty" value={DIFFICULTY[p.difficulty] ?? "?"} />
      </div>
      <CardActions onExplore={onExplore} onLesson={() => onLesson(g.book.id, p.chapter, p.concept)} />
    </>
  );
}

function CardActions({ onExplore, onLesson }: { onExplore: () => void; onLesson: () => void }) {
  return (
    <div className="gc-go">
      <button className="btn primary" onClick={onExplore}>
        <Telescope size={14} /> Explore planet
      </button>
      <button className="btn" onClick={onLesson}>
        Open the lesson <ArrowRight size={14} />
      </button>
    </div>
  );
}

function LinkCard({
  link,
  a,
  b,
  onPlanet,
}: {
  link: PlanetLink;
  a?: { g: Built; pl: Built["planets"][number] };
  b?: { g: Built; pl: Built["planets"][number] };
  onPlanet: (id: string) => void;
}) {
  if (!a || !b) return null;
  const where =
    a.g !== b.g ? "Across two books" : a.pl.p.chapter === b.pl.p.chapter ? "Inside one chapter" : `Chapter ${a.pl.p.chapter + 1} to chapter ${b.pl.p.chapter + 1}`;
  return (
    <>
      <div className="eyebrow">{link.kind === "ai" ? "Connection found by the AI" : "Shared key words"} · {where}</div>
      <div className="gc-pair">
        <button className="gc-link" onClick={() => onPlanet(a.pl.p.id)}>
          <span>{a.pl.p.title}</span>
          <span className="muted">{a.g.book.title} · ch. {a.pl.p.chapter + 1}</span>
        </button>
        <ArrowRight size={16} className="muted" />
        <button className="gc-link" onClick={() => onPlanet(b.pl.p.id)}>
          <span>{b.pl.p.title}</span>
          <span className="muted">{b.g.book.title} · ch. {b.pl.p.chapter + 1}</span>
        </button>
      </div>
      <p className="gc-why">{link.why}</p>
    </>
  );
}

function SystemCard({
  hit: { g, s },
  onPlanet,
  onLesson,
}: {
  hit: { g: Built; s: Sys };
  onPlanet: (id: string) => void;
  onLesson: (bookId: string, chapter: number, concept: number) => void;
}) {
  const planets = g.planets.filter((pl) => pl.sys === s);
  const quizzes = planets.reduce((n, pl) => n + pl.p.quizzes, 0);
  const first = planets.reduce((n, pl) => n + pl.p.first_try, 0);
  // The first concept not done yet, to carry on from.
  const done = new Set(planets.map((pl) => pl.p.concept));
  const next = Array.from({ length: s.concepts }, (_, i) => i).find((i) => !done.has(i));
  return (
    <>
      <div className="eyebrow">Star system · chapter {s.chapter + 1}</div>
      <h3>{s.title || `Chapter ${s.chapter + 1}`}</h3>
      <div className="gc-stats">
        <Stat label="Planets" value={String(s.lit)} sub={`of ${s.concepts} concepts`} />
        <Stat label="Done" value={`${s.concepts ? Math.round((s.lit / s.concepts) * 100) : 0}%`} />
        <Stat label="First-try quiz" value={quizzes ? `${Math.round((first / quizzes) * 100)}%` : "No quiz"} />
      </div>
      {planets.length > 0 && (
        <div className="gc-links">
          {planets.map((pl) => (
            <button key={pl.p.id} className="gc-link" onClick={() => onPlanet(pl.p.id)}>
              <span>{pl.p.title}</span>
              <span className="muted">{DIFFICULTY[pl.p.difficulty] ?? ""}</span>
            </button>
          ))}
        </div>
      )}
      {next !== undefined && (
        <button className="btn primary" onClick={() => onLesson(g.book.id, s.chapter, next)}>
          {planets.length ? "Continue this chapter" : "Start this chapter"} <ArrowRight size={14} />
        </button>
      )}
    </>
  );
}

function GalaxyCard({ g, bridges, name }: { g: Built; bridges: GalaxyData["bridges"]; name: (id: string) => string }) {
  const share = g.book.concepts ? Math.round((g.planets.length / g.book.concepts) * 100) : 0;
  const chapters = new Set(g.planets.map((p) => p.p.chapter)).size;
  return (
    <>
      <div className="eyebrow">{g.book.creators[0] ?? "Galaxy"}</div>
      <h3>{g.book.title}</h3>
      <div className="gc-stats">
        <Stat label="Planets" value={String(g.planets.length)} sub={g.book.concepts ? `of ${g.book.concepts} concepts` : undefined} />
        <Stat label="Explored" value={`${share}%`} />
        <Stat label="Chapters lit" value={String(chapters)} />
        <Stat label="Stars" value={(g.stars.length / STRIDE).toLocaleString()} sub={`from ${g.book.pages} pages`} />
      </div>
      {g.book.themes.length > 0 && <p className="gc-fun">Recurring themes: {g.book.themes.join(", ")}</p>}
      {bridges.map((b) => (
        <p key={b.a + b.b} className="gc-why">
          Bridged to <strong>{name(b.a === g.book.id ? b.b : b.a)}</strong> by {b.words.join(", ")}
        </p>
      ))}
    </>
  );
}

function Stat({ label, value, sub }: { label: string; value: string; sub?: string }) {
  return (
    <div className="gc-stat">
      <span className="gc-label">{label}</span>
      <strong>{value}</strong>
      {sub && <span className="muted">{sub}</span>}
    </div>
  );
}
