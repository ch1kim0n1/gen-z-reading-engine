/*
 * Small SVG charts for the global pages (Stats, Knowledge, Paths). Night Chart
 * marks: thin strokes, a 2px gap between segments, the state colors the moon
 * phases already use. Every mark carries a <title> for hover, and every chart
 * an aria-label, so nothing is color alone.
 */

import type { ReactNode } from "react";

export type Part = { value: number; tone: Tone; label: string };
/** good = demonstrated, gold = worth a review / accent, dim = read, faint = not started. */
export type Tone = "good" | "gold" | "dim" | "faint" | "warn";

const sum = (ps: Part[]) => ps.reduce((n, p) => n + p.value, 0);

/** A ring split into parts, with a headline in the middle. */
export function Ring({
  parts,
  size = 132,
  stroke = 10,
  label,
  children,
}: {
  parts: Part[];
  size?: number;
  stroke?: number;
  /** The headline in the middle, in words, for screen readers. */
  label?: string;
  children?: ReactNode;
}) {
  const total = sum(parts);
  const r = (size - stroke) / 2;
  const c = 2 * Math.PI * r;
  const gap = parts.filter((p) => p.value > 0).length > 1 ? 3 : 0;
  let at = 0;
  return (
    <div
      className="ring"
      style={{ width: size, height: size }}
      role="img"
      aria-label={[label, ...parts.map((p) => `${p.label} ${p.value}`)].filter(Boolean).join(", ")}
    >
      <svg width={size} height={size} viewBox={`0 0 ${size} ${size}`}>
        <circle cx={size / 2} cy={size / 2} r={r} className="ring-track" strokeWidth={stroke} />
        {total > 0 &&
          parts.map((p) => {
            if (!p.value) return null;
            // A small part still shows as a sliver instead of vanishing into the gap.
            const len = Math.max(1.5, (p.value / total) * c - gap);
            const arc = (
              <circle
                key={p.label}
                cx={size / 2}
                cy={size / 2}
                r={r}
                className={`ring-arc t-${p.tone}`}
                strokeWidth={stroke}
                strokeDasharray={`${len} ${c - len}`}
                strokeDashoffset={-at}
                transform={`rotate(-90 ${size / 2} ${size / 2})`}
              >
                <title>{`${p.label}: ${p.value}`}</title>
              </circle>
            );
            at += (p.value / total) * c;
            return arc;
          })}
      </svg>
      <div className="ring-center" aria-hidden>
        {children}
      </div>
    </div>
  );
}

/** Legend for a Ring: a swatch, the word and the count. */
export function Legend({ parts }: { parts: Part[] }) {
  return (
    <ul className="legend">
      {parts.map((p) => (
        <li key={p.label}>
          <i className={`t-${p.tone}`} aria-hidden /> {p.label} <strong>{p.value}</strong>
        </li>
      ))}
    </ul>
  );
}

/** 10 by 10 squares, one per percent: share of `of` that went right. */
export function Waffle({ share, label }: { share: number; label: string }) {
  const on = Math.round(share * 100);
  return (
    <div className="waffle" role="img" aria-label={label}>
      {Array.from({ length: 100 }, (_, i) => (
        <span key={i} className={i < on ? "on" : undefined} />
      ))}
    </div>
  );
}

/** Upright bars for a handful of named counts. */
export function Columns({ items, height = 96 }: { items: { label: string; value: number; tone: Tone }[]; height?: number }) {
  const max = Math.max(1, ...items.map((i) => i.value));
  return (
    <div className="columns" role="img" aria-label={items.map((i) => `${i.label} ${i.value}`).join(", ")}>
      {items.map((i) => (
        <div key={i.label} className="column" title={`${i.label}: ${i.value}`}>
          <strong>{i.value}</strong>
          <span className="column-well" style={{ height }}>
            <span className={`column-bar t-${i.tone}`} style={{ height: `${(i.value / max) * 100}%` }} />
          </span>
          <span className="muted">{i.label}</span>
        </div>
      ))}
    </div>
  );
}

/** One horizontal bar per row against a shared 0 to 100% scale. */
export function Bars({ rows }: { rows: { label: string; share: number | null; note: string; tone: Tone }[] }) {
  return (
    <div className="hbars">
      {rows.map((r) => (
        <div key={r.label} className="hbar" title={`${r.label}: ${r.note}`}>
          <span className="hbar-label">{r.label}</span>
          <span className="hbar-track" role="img" aria-label={`${r.label}: ${r.note}`}>
            {!!r.share && <span className={`hbar-fill t-${r.tone}`} style={{ width: `${Math.max(1, r.share * 100)}%` }} />}
          </span>
          <span className="hbar-note">{r.note}</span>
        </div>
      ))}
    </div>
  );
}
