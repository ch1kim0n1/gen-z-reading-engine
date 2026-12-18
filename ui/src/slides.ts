// V06: the slides of a presentation and moving through them. Pure, so `node src/slides.ts` checks it.

export type Depth = "overview" | "full";
/** `index` is the lesson part (-1: the title slide); `steps` is how many times Next reveals more on it. */
export type Slide = { index: number; steps: number };
export type At = { slide: number; step: number };

/** Parts that carry the idea; Overview shows only these, with one paragraph of each explanation. */
const OVERVIEW = new Set(["key_idea", "explain", "diagram", "steps", "timeline", "quote", "compare", "plot", "equation", "analogy"]);

export function slidesFor(parts: { type: string; paragraphs?: string[] }[], depth: Depth): Slide[] {
  const slides: Slide[] = [{ index: -1, steps: 1 }];
  parts.forEach((p, index) => {
    if (depth === "overview" && !OVERVIEW.has(p.type)) return;
    const steps = p.type === "explain" && depth === "full" ? Math.max(1, p.paragraphs?.length ?? 1) : 1;
    slides.push({ index, steps });
  });
  return slides;
}

/** Next reveals the next paragraph, then moves on; Back hides it again, or returns to the previous slide shown in full. */
export function move(slides: Slide[], at: At, dir: 1 | -1): At {
  if (dir === 1) {
    if (at.step + 1 < slides[at.slide].steps) return { slide: at.slide, step: at.step + 1 };
    return at.slide + 1 < slides.length ? { slide: at.slide + 1, step: 0 } : at;
  }
  if (at.step > 0) return { slide: at.slide, step: at.step - 1 };
  return at.slide > 0 ? { slide: at.slide - 1, step: slides[at.slide - 1].steps - 1 } : at;
}

/** Keep the same part on screen when the depth changes, or the nearest one before it. */
export function sameSpot(from: Slide[], to: Slide[], at: At): At {
  const index = from[at.slide]?.index ?? -1;
  let slide = 0;
  to.forEach((s, i) => {
    if (s.index <= index) slide = i;
  });
  return { slide, step: 0 };
}

if ((globalThis as { process?: { argv: string[] } }).process?.argv[1]?.endsWith("slides.ts")) {
  const eq = (a: unknown, b: unknown, what: string) => {
    if (JSON.stringify(a) !== JSON.stringify(b)) throw new Error(`${what}: ${JSON.stringify(a)} != ${JSON.stringify(b)}`);
  };
  const parts = [{ type: "explain", paragraphs: ["a", "b", "c"] }, { type: "quiz" }, { type: "key_idea" }];
  const full = slidesFor(parts, "full");
  const over = slidesFor(parts, "overview");
  eq(full, [{ index: -1, steps: 1 }, { index: 0, steps: 3 }, { index: 1, steps: 1 }, { index: 2, steps: 1 }], "full");
  eq(over, [{ index: -1, steps: 1 }, { index: 0, steps: 1 }, { index: 2, steps: 1 }], "overview skips practice, one paragraph");
  let at: At = { slide: 0, step: 0 };
  const path: string[] = [];
  for (let i = 0; i < 7; i++) {
    at = move(full, at, 1);
    path.push(`${at.slide}.${at.step}`);
  }
  eq(path, ["1.0", "1.1", "1.2", "2.0", "3.0", "3.0", "3.0"], "next reveals, then moves, then stops");
  eq(move(full, { slide: 2, step: 0 }, -1), { slide: 1, step: 2 }, "back shows the previous slide in full");
  eq(move(full, { slide: 0, step: 0 }, -1), { slide: 0, step: 0 }, "back stops at the start");
  eq(sameSpot(full, over, { slide: 2, step: 0 }), { slide: 1, step: 0 }, "quiz hidden: nearest earlier part");
  eq(sameSpot(over, full, { slide: 2, step: 0 }), { slide: 3, step: 0 }, "same part");
  eq(slidesFor([], "full"), [{ index: -1, steps: 1 }], "empty lesson: title only");
  console.log("slides ok");
}
