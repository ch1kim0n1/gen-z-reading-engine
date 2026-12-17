import { Sparkles } from "lucide-react";
import { type ReactNode, useId, useMemo, useState } from "react";
import { evaluate, parse } from "./formula";
import { Glyph, type GlyphName } from "./Glyphs";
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

type Control = { id: string; label: string; min: number; max: number; value?: number | null; unit?: string };
type Value = { id: string; label: string; expr: string; unit?: string };
type Mark = { kind: "count" | "meter" | "plot"; value: string; label?: string; glyph?: GlyphName; per?: number; max?: number; x?: string };
type Note = { value: string; below?: number; above?: number; text: string };

const fmt = (n: number) =>
  !Number.isFinite(n) ? "–" : Math.abs(n) >= 100 ? Math.round(n).toLocaleString("en-US") : (Math.round(n * 10) / 10).toLocaleString("en-US");

/** A figure composed from sliders, formulas and drawn marks that follow them live. */
export function Scene({
  title,
  caption,
  controls,
  values,
  marks,
  notes,
}: {
  title: string;
  caption?: string;
  controls: Control[];
  values: Value[];
  marks: Mark[];
  notes: Note[];
}) {
  const formulas = useMemo(
    () => values.flatMap((v) => {
      const e = parse(v.expr);
      return e ? [{ ...v, e }] : [];
    }),
    [values],
  );
  const [ctl, setCtl] = useState<Record<string, number>>(() =>
    Object.fromEntries(controls.map((c) => [c.id, c.value ?? c.min])),
  );
  const run = (c: Record<string, number>) => {
    const env = { ...c };
    for (const f of formulas) env[f.id] = evaluate(f.e, env);
    return env;
  };
  const env = run(ctl);
  const meta = (id: string) => {
    const v = values.find((x) => x.id === id);
    if (v) return { label: v.label, unit: v.unit ?? "" };
    const c = controls.find((x) => x.id === id);
    return { label: c?.label ?? id, unit: c?.unit ?? "" };
  };

  // Highest each value gets across the controls' ranges, for empty slots.
  const peaks = useMemo(() => {
    let envs: Record<string, number>[] = [{}];
    for (const c of controls)
      envs = envs.flatMap((e) => [0, 0.25, 0.5, 0.75, 1].map((t) => ({ ...e, [c.id]: c.min + (c.max - c.min) * t })));
    const top: Record<string, number> = {};
    for (const e of envs) {
      const r = { ...e };
      for (const f of formulas) r[f.id] = evaluate(f.e, r);
      for (const [k, v] of Object.entries(r)) if (Number.isFinite(v)) top[k] = Math.max(top[k] ?? 0, v);
    }
    return top;
  }, [controls, formulas]);

  const W = 880;
  const counts = marks.filter((m) => m.kind === "count").slice(0, 3);
  const meters = marks.filter((m) => m.kind === "meter");
  const plot = marks.find((m) => m.kind === "plot");
  const parts: ReactNode[] = [];
  let y = 0;

  if (counts.length) {
    const gap = 28;
    const fw = (W - gap * (counts.length - 1)) / counts.length;
    const slotsOf = (m: Mark) => Math.min(40, Math.ceil((peaks[m.value] ?? 0) / (m.per && m.per > 0 ? m.per : 1)));
    const most = Math.max(1, ...counts.map(slotsOf));
    const cell = Math.min(52, Math.max(34, Math.floor(fw / Math.min(most, 10))));
    const cols = Math.max(4, Math.floor(fw / cell));
    const rows = Math.ceil(most / cols);
    counts.forEach((m, i) => {
      const x0 = i * (fw + gap);
      const v = Math.max(0, env[m.value] ?? 0);
      const per = m.per && m.per > 0 ? m.per : 1;
      const n = Math.min(40, v / per);
      const slots = Math.max(slotsOf(m), Math.ceil(n));
      const whole = Math.floor(n);
      const { label, unit } = meta(m.value);
      parts.push(
        <g key={`c${i}`} className={`mark c${(i % 3) + 1}`}>
          <text x={x0} y={y + 16} className="fig-mark-label">{m.label || label}</text>
          <text x={x0} y={y + 44} className="fig-mark-value">
            {fmt(v)} <tspan className="fig-unit">{unit}</tspan>
          </text>
          {Array.from({ length: slots }, (_, k) => (
            <circle
              key={`s${k}`}
              cx={x0 + (k % cols) * cell + (cell - 4) / 2}
              cy={y + 58 + Math.floor(k / cols) * cell + (cell - 4) / 2}
              r={(cell - 4) * 0.3}
              className="fig-slot"
            />
          ))}
          {Array.from({ length: Math.ceil(n) }, (_, k) => (
            <Glyph
              key={k}
              name={m.glyph ?? "dot"}
              x={x0 + (k % cols) * cell}
              y={y + 58 + Math.floor(k / cols) * cell}
              size={cell - 4}
              style={{ opacity: k < whole ? 1 : Math.max(0.15, n - whole) }}
            />
          ))}
          <text x={x0} y={y + 58 + rows * cell + 12} className="fig-legend">
            each glyph = {fmt(per)} {unit}
          </text>
        </g>,
      );
    });
    y += 58 + rows * cell + 64;
  }

  if (plot) {
    const xs = controls.find((c) => c.id === plot.x) ?? controls[0];
    const H = 200;
    const L = 56;
    const pw = W - L - 12;
    const top = plot.max && plot.max > 0 ? plot.max : 1;
    const N = 80;
    const pts = Array.from({ length: N + 1 }, (_, i) => {
      const xv = xs.min + ((xs.max - xs.min) * i) / N;
      const yv = run({ ...ctl, [xs.id]: xv })[plot.value];
      return [L + (pw * i) / N, y + H - (H * Math.max(0, Math.min(top, Number.isFinite(yv) ? yv : 0))) / top];
    });
    const line = pts.map(([px, py], i) => `${i ? "L" : "M"}${px.toFixed(1)} ${py.toFixed(1)}`).join(" ");
    const cx = L + (pw * (ctl[xs.id] - xs.min)) / (xs.max - xs.min);
    const cyv = env[plot.value];
    const cy = y + H - (H * Math.max(0, Math.min(top, cyv))) / top;
    const { label, unit } = meta(plot.value);
    parts.push(
      <g key="plot" className="mark c2">
        <text x={L} y={y - 8} className="fig-mark-label">{plot.label || label}</text>
        <path d={`${line} L${L + pw} ${y + H} L${L} ${y + H} Z`} className="fig-area" />
        <path d={line} className="fig-curve" />
        <line x1={L} y1={y + H} x2={L + pw} y2={y + H} className="fig-axis" />
        <line x1={L} y1={y} x2={L} y2={y + H} className="fig-axis" />
        <text x={L - 8} y={y + 4} textAnchor="end" className="fig-tick">{fmt(top)}</text>
        <text x={L - 8} y={y + H} textAnchor="end" className="fig-tick">0</text>
        <text x={L} y={y + H + 18} className="fig-tick">{fmt(xs.min)}</text>
        <text x={L + pw} y={y + H + 18} textAnchor="end" className="fig-tick">{fmt(xs.max)} {xs.unit}</text>
        <text x={L + pw / 2} y={y + H + 18} textAnchor="middle" className="fig-tick">{xs.label}</text>
        <line x1={cx} y1={y} x2={cx} y2={y + H} className="fig-guide" />
        <circle cx={cx} cy={cy} r="7" className="fig-dot" />
        <text x={Math.min(cx + 12, L + pw - 4)} y={Math.max(y + 14, cy - 12)} textAnchor={cx > L + pw - 160 ? "end" : "start"} className="fig-mark-value small">
          {fmt(cyv)} <tspan className="fig-unit">{unit}</tspan>
        </text>
      </g>,
    );
    y += H + 46;
  }

  meters.forEach((m, i) => {
    const v = env[m.value];
    const top = m.max && m.max > 0 ? m.max : 1;
    const f = Math.max(0, Math.min(1, v / top));
    const { label, unit } = meta(m.value);
    parts.push(
      <g key={`m${i}`} className={`mark c${((i + 2) % 3) + 1}`}>
        {m.glyph && m.glyph !== "dot" && <Glyph name={m.glyph} x={0} y={y + 2} size={30} />}
        <text x={m.glyph && m.glyph !== "dot" ? 40 : 0} y={y + 14} className="fig-mark-label">{m.label || label}</text>
        <text x={W} y={y + 14} textAnchor="end" className="fig-mark-value small">
          {fmt(v)} <tspan className="fig-unit">{unit}</tspan>
        </text>
        <rect x={m.glyph && m.glyph !== "dot" ? 40 : 0} y={y + 22} width={W - (m.glyph && m.glyph !== "dot" ? 40 : 0)} height="12" rx="6" className="fig-track" />
        <rect x={m.glyph && m.glyph !== "dot" ? 40 : 0} y={y + 22} width={Math.max(12, f * (W - (m.glyph && m.glyph !== "dot" ? 40 : 0)))} height="12" rx="6" className="fig-fill fig-move" />
      </g>,
    );
    y += 52;
  });

  const active = notes.filter((n) => {
    const v = env[n.value];
    return (n.below != null && v < n.below) || (n.above != null && v > n.above);
  });
  const summary = marks.map((m) => `${m.label || meta(m.value).label}: ${fmt(env[m.value])} ${meta(m.value).unit}`).join("; ");

  return (
    <div className="card figure scene">
      <Kicker />
      <h2 className="block-title">{title}</h2>
      {caption && <p className="fig-caption">{caption}</p>}
      <svg viewBox={`0 -24 ${W} ${y + 30}`} role="img" aria-label={summary}>
        {parts}
      </svg>
      <p className="fig-notes" aria-live="polite">
        {active.map((n) => n.text).join(" ")}
      </p>
      <div className="fig-controls">
        {controls.map((c) => {
          const range = c.max - c.min;
          const step = range >= 20 && Number.isInteger(c.min) && Number.isInteger(c.max) ? 1 : range / 200;
          return (
            <label key={c.id} className="fig-control">
              <span className="fig-control-head">
                <span>{c.label}</span>
                <span className="fig-control-value">
                  {fmt(ctl[c.id])} {c.unit}
                </span>
              </span>
              <input
                type="range"
                min={c.min}
                max={c.max}
                step={step}
                value={ctl[c.id]}
                aria-valuetext={`${fmt(ctl[c.id])} ${c.unit ?? ""}`}
                onChange={(e) => setCtl((s) => ({ ...s, [c.id]: Number(e.target.value) }))}
              />
            </label>
          );
        })}
      </div>
    </div>
  );
}
