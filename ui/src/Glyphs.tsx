import type { ReactNode } from "react";

/* Hand-drawn glyphs for scene figures, on a 40 x 40 grid. "a" parts take the
   mark's color, "b" parts a light fill; every outline is the figure ink. The
   model can only name one of these. */

export type GlyphName =
  | "soldier" | "chariot" | "horse" | "coin" | "grain" | "cart" | "tent" | "city" | "flag"
  | "person" | "building" | "book" | "idea" | "clock" | "heart" | "shield" | "tree" | "spark" | "dot";

const G: Record<GlyphName, ReactNode> = {
  soldier: (
    <>
      <line x1="31" y1="4" x2="31" y2="37" />
      <path className="b" d="M28.5 8 L31 2.5 L33.5 8 Z" />
      <path className="a" d="M12 37 L14 21 Q20 17.5 26 21 L28 37 Z" />
      <circle className="b" cx="20" cy="13" r="5.5" />
      <path className="a" d="M13.8 12.5 Q14.5 5.5 20 5.5 Q25.5 5.5 26.2 12.5 Z" />
      <line x1="26" y1="24" x2="31" y2="22" />
    </>
  ),
  chariot: (
    <>
      <line x1="26" y1="24" x2="38" y2="20" />
      <path className="a" d="M5 13 L27 13 L25 26 L7 26 Z" />
      <circle className="b" cx="13" cy="29" r="8" />
      <circle cx="13" cy="29" r="1.6" className="a" />
      <path d="M13 21.5 V36.5 M5.5 29 H20.5 M7.7 23.7 L18.3 34.3 M18.3 23.7 L7.7 34.3" strokeWidth="1" />
    </>
  ),
  horse: (
    <>
      <path className="a" d="M8 18 Q8 13 14 13 L25 13 L29 6 Q31 4 33 6 L36 11 Q36.5 13 34 13.5 L31 13 L29 20 Q28 23 24 23 L12 23 Q8 23 8 18 Z" />
      <path d="M12 23 L11 35 M15 23 L16 35 M24 23 L23 35 M27 22 L29 35" />
      <path d="M8 16 Q4 18 4 24" />
      <circle cx="32" cy="8.5" r="0.9" fill="currentColor" stroke="none" />
    </>
  ),
  coin: (
    <>
      <circle className="a" cx="20" cy="20" r="14" />
      <circle cx="20" cy="20" r="10" strokeWidth="1" />
      <rect className="b" x="16.5" y="16.5" width="7" height="7" rx="0.8" />
    </>
  ),
  grain: (
    <>
      <path className="a" d="M12 14 Q8 24 10 32 Q12 37 20 37 Q28 37 30 32 Q32 24 28 14 Z" />
      <path className="b" d="M13 14 Q20 10.5 27 14 Q20 16.5 13 14 Z" />
      <path d="M17 9 Q20 4 23 9 M20 5 V12" />
      <path d="M15 25 Q20 22 25 25" strokeWidth="1" />
    </>
  ),
  cart: (
    <>
      <line x1="30" y1="22" x2="38" y2="16" />
      <path className="a" d="M4 12 L32 12 L30 24 L6 24 Z" />
      <path className="b" d="M8 12 Q12 5 18 9 Q23 4 28 12 Z" />
      <circle className="b" cx="11" cy="29" r="5.5" />
      <circle className="b" cx="26" cy="29" r="5.5" />
    </>
  ),
  tent: (
    <>
      <path className="a" d="M3 35 L20 6 L37 35 Z" />
      <path className="b" d="M15 35 L20 22 L25 35 Z" />
      <path d="M20 6 L20 2 L25 4 L20 6" />
    </>
  ),
  city: (
    <>
      <path className="a" d="M3 36 L3 18 L7 18 L7 21 L11 21 L11 18 L15 18 L15 21 L19 21 L19 18 L21 18 L21 21 L25 21 L25 18 L29 18 L29 21 L33 21 L33 18 L37 18 L37 36 Z" />
      <path className="b" d="M15 36 L15 29 Q20 23 25 29 L25 36 Z" />
      <path className="a" d="M16 18 L16 8 L24 8 L24 18 Z" />
      <path className="b" d="M15 8 L20 3 L25 8 Z" />
    </>
  ),
  flag: (
    <>
      <line x1="9" y1="4" x2="9" y2="37" />
      <path className="a" d="M9 6 Q16 2 22 6 Q28 10 34 6 L34 21 Q28 25 22 21 Q16 17 9 21 Z" />
      <circle className="b" cx="21.5" cy="13.5" r="3.5" />
    </>
  ),
  person: (
    <>
      <circle className="b" cx="20" cy="11" r="6" />
      <path className="a" d="M8 37 Q8 21 20 21 Q32 21 32 37 Z" />
    </>
  ),
  building: (
    <>
      <path className="a" d="M8 37 L8 6 L32 6 L32 37 Z" />
      <path className="b" d="M12 10 h5 v5 h-5 Z M23 10 h5 v5 h-5 Z M12 19 h5 v5 h-5 Z M23 19 h5 v5 h-5 Z M17 29 h6 v8 h-6 Z" strokeWidth="1" />
    </>
  ),
  book: (
    <>
      <path className="b" d="M20 10 Q13 6 4 8 L4 32 Q13 30 20 34 Z" />
      <path className="a" d="M20 10 Q27 6 36 8 L36 32 Q27 30 20 34 Z" />
      <path d="M8 14 Q12 13 16 14.5 M8 19 Q12 18 16 19.5 M8 24 Q12 23 16 24.5" strokeWidth="1" />
    </>
  ),
  idea: (
    <>
      <path className="a" d="M20 4 Q31 4 31 15 Q31 21 25.5 25 L25 29 L15 29 L14.5 25 Q9 21 9 15 Q9 4 20 4 Z" />
      <path className="b" d="M15 29 h10 v3 q0 3 -5 3 q-5 0 -5 -3 Z" />
      <path d="M17 18 L20 22 L23 18" strokeWidth="1.2" />
    </>
  ),
  clock: (
    <>
      <circle className="a" cx="20" cy="20" r="15" />
      <circle className="b" cx="20" cy="20" r="11" />
      <path d="M20 12 V20 L26 23" />
    </>
  ),
  heart: (
    <path className="a" d="M20 35 Q4 24 5 14 Q6 6 13 6 Q18 6 20 11 Q22 6 27 6 Q34 6 35 14 Q36 24 20 35 Z" />
  ),
  shield: (
    <>
      <path className="a" d="M20 3 L34 8 Q34 27 20 37 Q6 27 6 8 Z" />
      <path className="b" d="M20 9 L28 12 Q28 24 20 30 Z" />
    </>
  ),
  tree: (
    <>
      <path className="b" d="M17 37 L18 24 L22 24 L23 37 Z" />
      <circle className="a" cx="20" cy="16" r="12" />
      <path d="M14 15 Q17 12 20 14" strokeWidth="1" />
    </>
  ),
  spark: (
    <path className="a" d="M20 3 Q22 17 37 20 Q22 23 20 37 Q18 23 3 20 Q18 17 20 3 Z" />
  ),
  dot: <circle className="a" cx="20" cy="20" r="11" />,
};

export function Glyph({ name, x, y, size, style }: { name: GlyphName; x: number; y: number; size: number; style?: React.CSSProperties }) {
  return (
    <svg x={x} y={y} width={size} height={size} viewBox="0 0 40 40" className="glyph" style={style} aria-hidden>
      {G[name] ?? G.dot}
    </svg>
  );
}
