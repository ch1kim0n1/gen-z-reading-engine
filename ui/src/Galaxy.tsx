import { ArrowRight, Minus, Orbit, Plus, RefreshCw, Sparkles, X } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { coverHue, Thinking } from "./App";
import { api, bookHue, type Galaxy as GalaxyData, type GalaxyBook, type Planet, type PlanetLink } from "./api";

/*
 * The book galaxy. Every book is a spiral galaxy that exists from the moment
 * it is imported; each completed concept lights up one planet in it, on the
 * arm of its chapter (early chapters near the core, later ones further out).
 * Planets are linked by the AI's connections or shared key words, galaxies by
 * shared themes. Canvas 2D: one draw pass per frame, no per-star DOM.
 */

const TAU = Math.PI * 2;
const REDUCED = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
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
  planets: { p: Planet; d: number; a: number; size: number; hue: number; ring: boolean }[];
};

const STRIDE = 5;

function build(data: GalaxyData, tints: Map<string, number>): Built[] {
  // Golden-angle spiral: any number of books spreads evenly with no overlaps.
  return data.books.map((book, i) => {
    const r = rng(book.id);
    const radius = 240 + 34 * Math.sqrt(book.planets.length) + Math.min(60, book.pages / 8);
    const spread = 820;
    const wide = 1.6; // screens are wide: spread galaxies sideways
    const center = i === 0 ? { x: 0, y: 0 } : { x: wide * spread * Math.sqrt(i) * Math.cos(i * 2.39996), y: spread * Math.sqrt(i) * Math.sin(i * 2.39996) };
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
    const chapters = [...new Set(book.planets.map((p) => p.chapter))].sort((a, b) => a - b);
    const perChapter = new Map<number, number>();
    const planets = book.planets.map((p) => {
      const rank = chapters.indexOf(p.chapter);
      const nth = perChapter.get(p.chapter) ?? 0;
      perChapter.set(p.chapter, nth + 1);
      const d = 0.22 + (0.68 * (rank + 0.5)) / Math.max(1, chapters.length) + nth * 0.025;
      const a = ((p.chapter % arms) / arms) * TAU + d * twist + (nth * 0.2) / d + (r() - 0.5) * 0.08;
      return { p, d: Math.min(0.95, d), a, size: 7 + p.difficulty * 3.2, hue: (hue + p.chapter * 47) % 360, ring: p.difficulty >= 3 };
    });
    return { book, center, radius, hue, arms, twist, spin: r() < 0.5 ? 1 : -1, stars, nebulae, planets };
  });
}

/** Rotation at a given distance: the core turns faster than the rim. */
const turn = (g: Built, d: number, t: number) => (REDUCED ? 0 : (g.spin * t * 0.018) / (0.35 + d));

function planetPos(g: Built, pl: Built["planets"][number], t: number): Vec {
  const a = pl.a + turn(g, pl.d, t);
  return { x: g.center.x + Math.cos(a) * pl.d * g.radius, y: g.center.y + Math.sin(a) * pl.d * g.radius * 0.62 };
}

const ease = (x: number) => (x < 0.5 ? 4 * x * x * x : 1 - Math.pow(-2 * x + 2, 3) / 2);

type Pick =
  | { kind: "planet"; id: string; at: Vec }
  | { kind: "link"; link: PlanetLink; at: Vec }
  | { kind: "galaxy"; id: string; at: Vec };

export function Galaxy({
  focus,
  onLesson,
  fail,
}: {
  /** Book to fly into on open; omitted = the whole universe. */
  focus?: string;
  onLesson: (bookId: string, chapter: number, concept: number) => void;
  fail: (e: unknown) => void;
}) {
  const [data, setData] = useState<GalaxyData | null>(null);
  const [tints, setTints] = useState<Map<string, number>>(new Map());
  const [focused, setFocused] = useState<string | null>(focus ?? null);
  const [pick, setPick] = useState<Pick | null>(null);
  const [hover, setHover] = useState<Pick | null>(null);
  const [building, setBuilding] = useState(false);
  const canvas = useRef<HTMLCanvasElement>(null);
  const cam = useRef<Cam>({ x: 0, y: 0, k: 0.08 });
  const flight = useRef<{ from: Cam; to: Cam; start: number; ms: number } | null>(null);
  const hits = useRef<{ planets: { id: string; x: number; y: number; r: number }[]; galaxies: { id: string; x: number; y: number; r: number }[]; links: { link: PlanetLink; pts: Vec[] }[] }>({ planets: [], galaxies: [], links: [] });
  const hoverRef = useRef<Pick | null>(null);
  const pickRef = useRef<Pick | null>(null);
  hoverRef.current = hover;
  pickRef.current = pick;
  // Planets seen before: new ones are born with a flash the first time.
  const seen = useRef<Set<string>>(new Set(JSON.parse(localStorage.getItem("galaxySeen") ?? "[]")));
  const births = useRef(new Map<string, number>());

  const load = useCallback(() => api.galaxy().then(setData, fail), [fail]);
  useEffect(() => {
    load();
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
    const m = new Map<string, { g: Built; pl: Built["planets"][number] }>();
    for (const g of galaxies) for (const pl of g.planets) m.set(pl.p.id, { g, pl });
    return m;
  }, [galaxies]);

  const view = () => {
    const c = canvas.current!;
    return { w: c.clientWidth, h: c.clientHeight };
  };
  const fitAll = useCallback((): Cam => {
    if (!galaxies.length) return { x: 0, y: 0, k: 0.5 };
    const xs = galaxies.flatMap((g) => [g.center.x - g.radius, g.center.x + g.radius]);
    const ys = galaxies.flatMap((g) => [g.center.y - g.radius * 0.7, g.center.y + g.radius * 0.7]);
    const { w, h } = view();
    const k = Math.min(1.1, 0.85 * Math.min(w / (Math.max(...xs) - Math.min(...xs)), h / (Math.max(...ys) - Math.min(...ys))));
    return { x: (Math.max(...xs) + Math.min(...xs)) / 2, y: (Math.max(...ys) + Math.min(...ys)) / 2, k };
  }, [galaxies]);
  const fitGalaxy = (g: Built): Cam => {
    const { w, h } = view();
    return { x: g.center.x, y: g.center.y, k: Math.min(w / (g.radius * 2.5), h / (g.radius * 1.75)) };
  };
  const fly = (to: Cam, ms = 1400) => {
    flight.current = { from: { ...cam.current }, to, start: performance.now(), ms: REDUCED ? 1 : ms };
  };

  // First open: start far out and fly to the book, or to the whole universe.
  const opened = useRef(false);
  useEffect(() => {
    if (opened.current || !galaxies.length || !canvas.current) return;
    opened.current = true;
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
    const hit = planetById.get(id);
    if (!hit) return;
    setFocused(hit.g.book.id);
    const p = planetPos(hit.g, hit.pl, performance.now() / 1000);
    fly({ x: p.x, y: p.y, k: Math.max(cam.current.k, fitGalaxy(hit.g).k * 1.8) }, 900);
    setPick({ kind: "planet", id, at: { x: view().w / 2, y: view().h / 2 } });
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
      const t = now / 1000;
      const dpr = window.devicePixelRatio || 1;
      const w = c.clientWidth;
      const h = c.clientHeight;
      if (c.width !== Math.round(w * dpr) || c.height !== Math.round(h * dpr)) {
        c.width = Math.round(w * dpr);
        c.height = Math.round(h * dpr);
      }
      const f = flight.current;
      if (f) {
        const x = Math.min(1, (now - f.start) / f.ms);
        const e = ease(x);
        // Zoom in log space so the fly-in feels like constant speed.
        const k = Math.exp(Math.log(f.from.k) + (Math.log(f.to.k) - Math.log(f.from.k)) * e);
        cam.current = { x: f.from.x + (f.to.x - f.from.x) * e, y: f.from.y + (f.to.y - f.from.y) * e, k };
        if (x >= 1) flight.current = null;
      }
      const { x: cx, y: cy, k } = cam.current;
      const S = (p: Vec): Vec => ({ x: (p.x - cx) * k + w / 2, y: (p.y - cy) * k + h / 2 });

      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      const bg = ctx.createRadialGradient(w * 0.5, h * 0.45, 0, w * 0.5, h * 0.5, Math.max(w, h) * 0.8);
      bg.addColorStop(0, "#0b0c1d");
      bg.addColorStop(1, "#030308");
      ctx.fillStyle = bg;
      ctx.fillRect(0, 0, w, h);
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
      const gals: typeof hits.current.galaxies = [];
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
          const neb = ctx.createRadialGradient(p.x, p.y, 0, p.x, p.y, s);
          neb.addColorStop(0, `hsla(${(g.hue + n.h + 360) % 360},85%,60%,${0.18 * dim})`);
          neb.addColorStop(1, "hsla(0,0%,0%,0)");
          ctx.fillStyle = neb;
          ctx.fillRect(p.x - s, p.y - s, s * 2, s * 2);
        }
        // Stars, thinned when the galaxy is small on screen.
        const step = R < 60 ? 4 : R < 160 ? 2 : 1;
        const st = g.stars;
        for (let i = 0; i < st.length; i += STRIDE * step) {
          const d = st[i];
          const a = st[i + 1] + turn(g, d, t);
          const x = C.x + Math.cos(a) * d * R;
          const y = C.y + Math.sin(a) * d * R * 0.62;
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
        const core = ctx.createRadialGradient(0, 0, 0, 0, 0, R * 0.5);
        core.addColorStop(0, `hsla(${(g.hue + 30) % 360},60%,97%,${0.95 * dim})`);
        core.addColorStop(0.08, `hsla(${(g.hue + 25) % 360},80%,85%,${0.7 * dim})`);
        core.addColorStop(0.35, `hsla(${(g.hue + 15) % 360},85%,65%,${0.22 * dim})`);
        core.addColorStop(1, "hsla(0,0%,0%,0)");
        ctx.fillStyle = core;
        ctx.fillRect(-R * 0.5, -R * 0.5, R, R);
        ctx.restore();
        // Galaxy name, in the universe view.
        if (!focused || focused !== g.book.id) {
          ctx.globalCompositeOperation = "source-over";
          ctx.textAlign = "center";
          ctx.font = "600 13px -apple-system, 'Segoe UI', system-ui, sans-serif";
          const ghov = hov?.kind === "galaxy" && hov.id === g.book.id;
          ctx.fillStyle = `rgba(255,255,255,${ghov ? 0.95 : 0.7 * dim})`;
          ctx.fillText(g.book.title.length > 42 ? g.book.title.slice(0, 40) + "…" : g.book.title, C.x, C.y + R * 0.7 + 22);
          ctx.font = "12px -apple-system, 'Segoe UI', system-ui, sans-serif";
          ctx.fillStyle = `rgba(255,255,255,${0.45 * dim})`;
          const n = g.book.planets.length;
          ctx.fillText(n ? `${n} planet${n === 1 ? "" : "s"}` : "No planets yet", C.x, C.y + R * 0.7 + 40);
          ctx.globalCompositeOperation = "lighter";
        }
        for (const pl of g.planets) {
          const P = S(planetPos(g, pl, t));
          planets.push({ id: pl.p.id, x: P.x, y: P.y, r: Math.max(6, pl.size * k * 1.4) });
        }
      }

      // Links between planets: curves bowed toward their galaxy's core, with a travelling pulse.
      const linkHits: typeof hits.current.links = [];
      for (const l of data.links) {
        const a = planetById.get(l.from);
        const b = planetById.get(l.to);
        if (!a || !b) continue;
        const A = S(planetPos(a.g, a.pl, t));
        const B = S(planetPos(b.g, b.pl, t));
        const mid = { x: (A.x + B.x) / 2, y: (A.y + B.y) / 2 };
        const core = a.g === b.g ? S(a.g.center) : { x: mid.x, y: mid.y - 80 * k };
        const ctl = { x: mid.x + (core.x - mid.x) * 0.35, y: mid.y + (core.y - mid.y) * 0.35 };
        const on =
          (hov?.kind === "link" && hov.link === l) ||
          (sel?.kind === "link" && sel.link === l) ||
          lit(l.from) ||
          lit(l.to);
        const grad = ctx.createLinearGradient(A.x, A.y, B.x, B.y);
        grad.addColorStop(0, `hsla(${a.pl.hue},90%,72%,${on ? 0.9 : 0.32})`);
        grad.addColorStop(1, `hsla(${b.pl.hue},90%,72%,${on ? 0.9 : 0.32})`);
        ctx.strokeStyle = grad;
        ctx.lineWidth = on ? 2.4 : 1.2;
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
        const u = (t * 0.22 + (l.from.length % 7) / 7) % 1;
        const q = pts[Math.round(u * 16)];
        const pulse = ctx.createRadialGradient(q.x, q.y, 0, q.x, q.y, on ? 9 : 6);
        pulse.addColorStop(0, `hsla(${a.pl.hue},100%,90%,0.9)`);
        pulse.addColorStop(1, "hsla(0,0%,0%,0)");
        ctx.fillStyle = pulse;
        ctx.fillRect(q.x - 10, q.y - 10, 20, 20);
      }

      // Planets: shaded spheres with an atmosphere; Advanced concepts get rings.
      for (const g of galaxies) {
        for (const pl of g.planets) {
          const P = S(planetPos(g, pl, t));
          if (P.x < -40 || P.x > w + 40 || P.y < -40 || P.y > h + 40) continue;
          let born = 1;
          if (!seen.current.has(pl.p.id) && focused === g.book.id && !flight.current) {
            if (!births.current.has(pl.p.id)) births.current.set(pl.p.id, now + births.current.size * 220);
            born = Math.max(0.001, Math.min(1, (now - births.current.get(pl.p.id)!) / 1600));
            if (born >= 1) {
              seen.current.add(pl.p.id);
              localStorage.setItem("galaxySeen", JSON.stringify([...seen.current]));
            }
          } else if (!seen.current.has(pl.p.id)) born = 0.001;
          const grow = born < 1 ? 1 - Math.pow(1 - born, 3) : 1;
          const r = Math.max(2.2, pl.size * k * 1.15) * (lit(pl.p.id) ? 1.25 : 1) * grow;
          // Birth flash: an expanding ring.
          if (born < 1 && born > 0.001) {
            ctx.strokeStyle = `hsla(${pl.hue},100%,85%,${1 - born})`;
            ctx.lineWidth = 2;
            ctx.beginPath();
            ctx.arc(P.x, P.y, r + born * 60, 0, TAU);
            ctx.stroke();
          }
          const atm = ctx.createRadialGradient(P.x, P.y, r * 0.6, P.x, P.y, r * 3.2);
          atm.addColorStop(0, `hsla(${pl.hue},95%,65%,${lit(pl.p.id) ? 0.55 : 0.32})`);
          atm.addColorStop(1, "hsla(0,0%,0%,0)");
          ctx.fillStyle = atm;
          ctx.fillRect(P.x - r * 3.2, P.y - r * 3.2, r * 6.4, r * 6.4);
          ctx.globalCompositeOperation = "source-over";
          if (pl.ring) {
            ctx.strokeStyle = `hsla(${(pl.hue + 30) % 360},70%,80%,0.55)`;
            ctx.lineWidth = Math.max(1, r * 0.22);
            ctx.beginPath();
            ctx.ellipse(P.x, P.y, r * 1.9, r * 0.55, -0.35, Math.PI * 0.95, Math.PI * 2.05);
            ctx.stroke();
          }
          const body = ctx.createRadialGradient(P.x - r * 0.4, P.y - r * 0.45, r * 0.1, P.x, P.y, r);
          body.addColorStop(0, `hsl(${pl.hue},90%,82%)`);
          body.addColorStop(0.55, `hsl(${pl.hue},70%,50%)`);
          body.addColorStop(1, `hsl(${(pl.hue + 20) % 360},70%,16%)`);
          ctx.fillStyle = body;
          ctx.beginPath();
          ctx.arc(P.x, P.y, r, 0, TAU);
          ctx.fill();
          if (pl.ring) {
            ctx.beginPath();
            ctx.ellipse(P.x, P.y, r * 1.9, r * 0.55, -0.35, Math.PI * 0.05, Math.PI * 0.95);
            ctx.stroke();
          }
          if (focused === g.book.id && (k > 0.9 || lit(pl.p.id))) {
            ctx.font = `${lit(pl.p.id) ? 600 : 500} 12px -apple-system, 'Segoe UI', system-ui, sans-serif`;
            ctx.textAlign = "center";
            ctx.fillStyle = `rgba(255,255,255,${lit(pl.p.id) ? 0.95 : 0.6})`;
            ctx.fillText(pl.p.title.length > 34 ? pl.p.title.slice(0, 32) + "…" : pl.p.title, P.x, P.y + r + 16);
          }
          ctx.globalCompositeOperation = "lighter";
        }
      }
      ctx.globalCompositeOperation = "source-over";
      hits.current = { planets, galaxies: gals, links: linkHits };
      raf = requestAnimationFrame(frame);
    };
    raf = requestAnimationFrame(frame);
    return () => cancelAnimationFrame(raf);
  }, [data, galaxies, byId, planetById, focused]);

  // ------------------------------------------------------------- input
  const hitTest = (x: number, y: number): Pick | null => {
    const { planets, links, galaxies: gals } = hits.current;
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
    for (const g of gals) if (Math.hypot(g.x - x, (g.y - y) / 0.62) <= g.r * 0.9) return { kind: "galaxy", id: g.id, at: { x, y } };
    return null;
  };
  const drag = useRef<{ x: number; y: number; moved: boolean } | null>(null);
  const local = (e: { clientX: number; clientY: number }) => {
    const r = canvas.current!.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  };
  const onDown = (e: React.PointerEvent) => {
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
      cam.current = { ...cam.current, x: cam.current.x - dx / cam.current.k, y: cam.current.y - dy / cam.current.k };
      return;
    }
    const h = hitTest(p.x, p.y);
    setHover((old) => (old?.kind === h?.kind && (old as { id?: string })?.id === (h as { id?: string })?.id && (old as { link?: PlanetLink })?.link === (h as { link?: PlanetLink })?.link ? old : h));
  };
  const onUp = (e: React.PointerEvent) => {
    const d = drag.current;
    drag.current = null;
    if (d?.moved) return;
    const h = hitTest(local(e).x, local(e).y);
    if (!h) return setPick(null);
    if (h.kind === "galaxy" && h.id !== focused) return enter(h.id);
    if (h.kind === "galaxy") return setPick(h);
    setPick(h);
  };
  const onWheel = (e: React.WheelEvent) => {
    const p = local(e);
    const { w, h } = view();
    const c = cam.current;
    const k = Math.min(6, Math.max(0.02, c.k * (e.deltaY < 0 ? 1.15 : 1 / 1.15)));
    // Keep the point under the cursor fixed.
    const wx = (p.x - w / 2) / c.k + c.x;
    const wy = (p.y - h / 2) / c.k + c.y;
    flight.current = null;
    cam.current = { k, x: wx - (p.x - w / 2) / k, y: wy - (p.y - h / 2) / k };
  };
  const zoomBy = (f: number) => fly({ ...cam.current, k: Math.min(6, Math.max(0.02, cam.current.k * f)) }, 350);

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

  return (
    <div className="galaxy-view">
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
      />

      <div className="galaxy-hud">
        <div>
          <span className="eyebrow">{fg ? "Book galaxy" : "Your universe"}</span>
          <h2>{fg ? fg.book.title : `${galaxies.length} galax${galaxies.length === 1 ? "y" : "ies"} · ${total} planet${total === 1 ? "" : "s"}`}</h2>
          <p className="muted">
            {fg
              ? fg.planets.length
                ? `${fg.planets.length} of ${fg.book.concepts || fg.book.mapped || "?"} concepts lit up. Complete more to grow this galaxy.`
                : "No planets yet. Complete a concept (read it and pass its quiz) and its planet appears here."
              : "Each book is a galaxy. Click one to fly in."}
          </p>
        </div>
        <div className="galaxy-tools">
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
        <span><i className="solid" /> Linked by the AI</span>
        <span><i className="dashed" /> Shared key words</span>
        <span><i className="ring" /> Advanced concept</span>
      </div>

      {/* Keyboard and screen-reader access to the planets drawn on the canvas. */}
      <ul className="sr-only">
        {galaxies.map((g) => (
          <li key={g.book.id}>
            <button onClick={() => enter(g.book.id)}>{g.book.title} galaxy</button>
            <ul>
              {g.planets.map((pl) => (
                <li key={pl.p.id}>
                  <button onClick={() => toPlanet(pl.p.id)}>{pl.p.title}</button>
                </li>
              ))}
            </ul>
          </li>
        ))}
      </ul>

      <AnimatePresence>
        {pick && (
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
                links={data.links.filter((l) => l.from === pick.id || l.to === pick.id)}
                name={(id) => planetById.get(id)?.pl.p.title ?? id}
                onPlanet={toPlanet}
                onLesson={onLesson}
              />
            )}
            {pick.kind === "link" && (
              <LinkCard link={pick.link} a={planetById.get(pick.link.from)} b={planetById.get(pick.link.to)} onPlanet={toPlanet} />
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
  onLesson,
}: {
  hit: { g: Built; pl: Built["planets"][number] };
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
      <button className="btn primary" onClick={() => onLesson(g.book.id, p.chapter, p.concept)}>
        Open the lesson <ArrowRight size={14} />
      </button>
    </>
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
