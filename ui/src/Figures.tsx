import { Sparkles } from "lucide-react";
import { useId, useState } from "react";
import type { Side } from "./api";
import { Tip } from "./Tip";

/** Says who set the figure up: the AI, from the chapter. */
function Kicker() {
  return (
    <div className="kicker">
      Try it{" "}
      <Tip text="The AI set up this figure from the chapter. The drawing is fixed; the labels and stages are the AI's reading of the book.">
        <span className="badge ai" tabIndex={0}>
          <Sparkles size={11} /> AI figure
        </span>
      </Tip>
    </div>
  );
}

/* Interactive concept figures. The model only fills the parameters (validated
   in the teaching core); the drawing and controls are ours. Colors come from
   the book's hue, so a figure belongs to the book world it appears in. */

export function Balance({
  title,
  left,
  right,
  factors,
}: {
  title: string;
  left: string;
  right: string;
  factors: { label: string; side: Side }[];
}) {
  const book = factors.map((f) => f.side);
  const [sides, setSides] = useState<Side[]>(book);
  const changed = sides.some((s, i) => s !== book[i]);
  const ours = sides.flatMap((s, i) => (s === "left" ? [i] : []));
  const theirs = sides.flatMap((s, i) => (s === "right" ? [i] : []));
  const diff = ours.length - theirs.length;
  const deg = Math.max(-10, Math.min(10, -diff * 2.5)); // the heavier side goes down
  const rad = (deg * Math.PI) / 180;
  const P = { x: 440, y: 129 };
  const ARM = 230;
  const verdict = diff > 0 ? `${left} ahead` : diff < 0 ? `${right} ahead` : ours.length ? "Evenly balanced" : "Nothing weighed yet";
  const counts = `${ours.length} for ${left}, ${theirs.length} for ${right}, ${sides.length - ours.length - theirs.length} even`;
  const set = (i: number, s: Side) => setSides((xs) => xs.map((x, j) => (j === i ? s : x)));

  return (
    <div className="card figure">
      <Kicker />
      <h2 className="block-title">{title}</h2>
      <svg viewBox="0 0 880 400" role="img" aria-label={`Balance: ${verdict}. ${counts}.`}>
        <text x="440" y="40" textAnchor="middle" className={`fig-verdict ${diff > 0 ? "s-left" : diff < 0 ? "s-right" : ""}`}>
          {verdict}
        </text>
        <text x="440" y="64" textAnchor="middle" className="fig-sub">
          {counts}
        </text>
        <line x1="250" y1="378" x2="630" y2="378" className="fig-ink" />
        <path d="M440 132 L490 378 L390 378 Z" className="fig-solid" />
        <g className="fig-move" style={{ transform: `rotate(${deg}deg)`, transformOrigin: `${P.x}px ${P.y}px` }}>
          <rect x="190" y="122" width="500" height="14" rx="7" className="fig-solid" />
          <circle cx={P.x} cy={P.y} r="9" className="fig-hole" />
        </g>
        <Pan x={P.x - ARM * Math.cos(rad)} y={P.y - ARM * Math.sin(rad)} side="left" name={left} ids={ours} />
        <Pan x={P.x + ARM * Math.cos(rad)} y={P.y + ARM * Math.sin(rad)} side="right" name={right} ids={theirs} />
      </svg>
      <div className="fig-rows">
        {factors.map((f, i) => (
          <div className="fig-row" key={i}>
            <span className="n">{i + 1}</span>
            <span className="q">
              {f.label}
              {sides[i] !== book[i] && <span className="fig-was"> The book: {book[i] === "even" ? "even" : book[i] === "left" ? left : right}</span>}
            </span>
            <span className="seg" role="group" aria-label={`${f.label}: which side`}>
              {(["left", "even", "right"] as Side[]).map((s) => (
                <button key={s} type="button" className={`s-${s}`} aria-pressed={sides[i] === s} onClick={() => set(i, s)}>
                  {s === "left" ? left : s === "right" ? right : "Even"}
                </button>
              ))}
            </span>
          </div>
        ))}
      </div>
      {changed && (
        <button type="button" className="fig-link" onClick={() => setSides(book)}>
          Back to the book's view
        </button>
      )}
    </div>
  );
}

function Pan({ x, y, side, name, ids }: { x: number; y: number; side: Side; name: string; ids: number[] }) {
  const H = 120;
  return (
    <g className="fig-move" style={{ transform: `translate(${x}px, ${y}px)` }} data-side={side}>
      <line x1="0" y1="0" x2="-62" y2={H} className="fig-ink thin" />
      <line x1="0" y1="0" x2="62" y2={H} className="fig-ink thin" />
      <path d={`M-78 ${H} Q0 ${H + 34} 78 ${H} Z`} className="fig-solid" />
      <circle r="4" className="fig-hole" />
      {ids.map((id, k) => {
        const row = Math.floor(k / 4);
        const cx = -51 + (k % 4) * 34 + (row % 2 ? 17 : 0);
        const cy = H - 15 - row * 26;
        return (
          <g key={id}>
            <rect x={cx - 14} y={cy - 11} width="28" height="24" rx="9" className={`fig-stone s-${side}`} />
            <text x={cx} y={cy + 5} textAnchor="middle" className="fig-stone-n">
              {id + 1}
            </text>
          </g>
        );
      })}
      <text y={H + 54} textAnchor="middle" className={`fig-label s-${side}`}>
        {name} {ids.length}
      </text>
    </g>
  );
}

export function Dial({
  title,
  input,
  low,
  high,
  stages,
}: {
  title: string;
  input: string;
  low: string;
  high: string;
  stages: { label: string; detail: string }[];
}) {
  const id = useId();
  const [v, setV] = useState(0);
  const n = stages.length;
  const at = Math.min(n - 1, Math.floor((v / 100) * n));
  const stage = stages[at];
  // A half dial from 180deg (low) to 0deg (high), one arc per stage.
  const C = { x: 440, y: 290 };
  const R = 200;
  const pt = (t: number, r = R) => {
    const a = Math.PI * (1 - t);
    return [C.x + r * Math.cos(a), C.y - r * Math.sin(a)];
  };
  const arc = (t0: number, t1: number) => {
    const [x0, y0] = pt(t0);
    const [x1, y1] = pt(t1);
    const [x2, y2] = pt(t1, R - 46);
    const [x3, y3] = pt(t0, R - 46);
    return `M${x0} ${y0} A${R} ${R} 0 0 1 ${x1} ${y1} L${x2} ${y2} A${R - 46} ${R - 46} 0 0 0 ${x3} ${y3} Z`;
  };
  const needle = 180 * (v / 100) - 180;

  return (
    <div className="card figure">
      <Kicker />
      <h2 className="block-title">{title}</h2>
      <svg viewBox="0 0 880 380" role="img" aria-label={`${input}: ${stage.label}. ${stage.detail}`}>
        {stages.map((s, i) => {
          const [lx, ly] = pt((i + 0.5) / n, R + 26);
          return (
            <g key={i} className={i === at ? "fig-stage on" : "fig-stage"}>
              <path d={arc(i / n, (i + 1) / n)} style={{ opacity: 0.3 + (0.7 * (i + 1)) / n }} />
              <text x={lx} y={ly} textAnchor={lx < C.x - 20 ? "end" : lx > C.x + 20 ? "start" : "middle"} className="fig-stage-name">
                {s.label}
              </text>
            </g>
          );
        })}
        <g className="fig-move" style={{ transform: `rotate(${needle}deg)`, transformOrigin: `${C.x}px ${C.y}px` }}>
          <path d={`M${C.x} ${C.y - 9} L${C.x + R - 30} ${C.y} L${C.x} ${C.y + 9} Z`} className="fig-needle" />
        </g>
        <circle cx={C.x} cy={C.y} r="16" className="fig-solid" />
        <circle cx={C.x} cy={C.y} r="4" className="fig-hole" />
        <text x={C.x} y={C.y + 52} textAnchor="middle" className="fig-verdict s-left">
          {stage.label}
        </text>
      </svg>
      <p className="fig-detail" aria-live="polite">
        {stage.detail}
      </p>
      <label className="fig-dial" htmlFor={id}>
        <span className="fig-input">{input}</span>
        <input
          id={id}
          type="range"
          min={0}
          max={100}
          value={v}
          aria-valuetext={stage.label}
          onChange={(e) => setV(Number(e.target.value))}
        />
        <span className="fig-ends">
          <span>{low}</span>
          <span>{high}</span>
        </span>
      </label>
    </div>
  );
}
