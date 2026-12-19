import { memo } from "react";

/* The shell's one decoration (Night Chart, docs/design/DESIGN-SYSTEM.md): a polar star
   chart. Meridians radiate from a pole above the window, parallels ring it, and stars of
   a few magnitudes are plotted at fixed places. Drawn once, at very low contrast. */

const W = 1600, H = 1000, POLE = { x: 1280, y: -260 };

// A fixed seed, so the sky is the same every launch.
function stars() {
  let s = 7;
  const rnd = () => ((s = (s * 16807) % 2147483647) - 1) / 2147483646;
  return Array.from({ length: 150 }, () => {
    const m = rnd();
    return { x: rnd() * W, y: rnd() * H, r: m > 0.97 ? 2 : m > 0.85 ? 1.4 : 0.8, o: m > 0.85 ? 0.75 : 0.35 + m * 0.3 };
  });
}
const STARS = stars();

export const Sky = memo(function Sky() {
  const meridians = Array.from({ length: 24 }, (_, i) => (i * 15 * Math.PI) / 180);
  return (
    <>
    <svg className="sky" viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="xMidYMid slice" aria-hidden>
      <g className="graticule">
        {[360, 620, 880, 1140, 1400].map((r) => <circle key={r} cx={POLE.x} cy={POLE.y} r={r} />)}
        {meridians.map((a) => (
          <line key={a} x1={POLE.x + Math.cos(a) * 120} y1={POLE.y + Math.sin(a) * 120} x2={POLE.x + Math.cos(a) * 2400} y2={POLE.y + Math.sin(a) * 2400} />
        ))}
      </g>
    </svg>
    {/* A layer of its own: styles.css keeps stars out of the text column, where they look like stray dots. */}
    <svg className="sky plotted" viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="xMidYMid slice" aria-hidden>
      {STARS.map((p, i) => <circle key={i} cx={p.x} cy={p.y} r={p.r} opacity={p.o} />)}
    </svg>
    </>
  );
});
