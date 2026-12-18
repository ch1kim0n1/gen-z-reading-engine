// Where a moment of a narration falls among its clips. Self-check: node src/clips.ts

type Timed = { ms: number };

/** Milliseconds before clip `i` starts, with the whole length last. */
export const starts = (clips: Timed[]): number[] =>
  clips.reduce((out, c) => [...out, out[out.length - 1] + c.ms], [0]);

/** The clip that plays at `ms`, and the seconds into it. */
export function locate(clips: Timed[], ms: number): { clip: number; at: number } {
  const from = starts(clips);
  let clip = 0;
  while (clip < clips.length - 1 && ms >= from[clip + 1]) clip++;
  const inside = Math.min(Math.max(ms - from[clip], 0), clips[clip]?.ms ?? 0);
  return { clip, at: inside / 1000 };
}

if ((globalThis as { process?: { argv: string[] } }).process?.argv[1]?.endsWith("clips.ts")) {
  const eq = (a: unknown, b: unknown, what: string) => {
    if (JSON.stringify(a) !== JSON.stringify(b)) throw new Error(`${what}: ${JSON.stringify(a)} != ${JSON.stringify(b)}`);
  };
  const clips = [{ ms: 1000 }, { ms: 2000 }, { ms: 500 }];
  eq(starts(clips), [0, 1000, 3000, 3500], "starts, then the length");
  eq(locate(clips, 0), { clip: 0, at: 0 }, "beginning");
  eq(locate(clips, 999), { clip: 0, at: 0.999 }, "inside the first");
  eq(locate(clips, 1000), { clip: 1, at: 0 }, "a boundary belongs to the next clip");
  eq(locate(clips, 9000), { clip: 2, at: 0.5 }, "past the end stops at the end");
  eq(locate(clips, -5), { clip: 0, at: 0 }, "before the beginning");
  eq(locate([], 10), { clip: 0, at: 0 }, "no clips");
  console.log("clips ok");
}
