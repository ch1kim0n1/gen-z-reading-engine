/*
 * Small SVG charts for the global pages (Stats, Knowledge, Paths). Night Chart
 * marks: thin strokes, a 2px gap between segments, the state colors the moon
 * phases already use. Every mark carries a <title> for hover, and every chart
 * an aria-label, so nothing is color alone.
 */

export type Part = { value: number; tone: Tone; label: string };
/** good = demonstrated, gold = worth a review, dim = read, faint = not started, chart = a plain amount. */
export type Tone = "good" | "gold" | "dim" | "faint" | "chart";

/** Heights of a constellation's nodes, 0 to 1: the same seed always draws the same shape. */
export function wave(seed: string) {
  const start = [...seed].reduce((a, c) => (a * 31 + c.charCodeAt(0)) >>> 0, 7);
  return (i: number) => (Math.sin(start + i * 2.1) + 1) / 2;
}

/** Steps in order as a constellation: one node each, filled once done. The words stand beside it. */
export function Constellation({ filled, seed }: { filled: boolean[]; seed: string }) {
  // shortcut: past 14 steps the nodes shrink to specks in a narrow column, so only the count stays. Wrap the line if long paths become common.
  if (filled.length > 14) return null;
  const y = wave(seed);
  const at = (i: number): [number, number] => [8 + i * 26, 7 + Math.round(y(i) * 14)];
  const width = 16 + Math.max(0, filled.length - 1) * 26;
  return (
    <svg className="constellation" viewBox={`0 0 ${width} 28`} width={width} aria-hidden>
      <polyline points={filled.map((_, i) => at(i).join(",")).join(" ")} />
      {filled.map((on, i) => (
        <circle key={i} cx={at(i)[0]} cy={at(i)[1]} r={on ? 5 : 4} className={on ? "read" : ""} />
      ))}
    </svg>
  );
}

/** One bar split into parts. `share` is its length against the longest bar of a list. Leave out `label` only where the words beside it say the same. */
export function Stack({ parts, label, share = 1 }: { parts: Part[]; label?: string; share?: number }) {
  return (
    <span
      className="stack"
      role={label && "img"}
      aria-hidden={!label}
      aria-label={label && [label, ...parts.map((p) => `${p.label} ${p.value}`)].join(", ")}
      style={{ width: `${Math.max(2, share * 100)}%` }}
    >
      {parts.map((p) =>
        p.value > 0 ? <span key={p.label} className={`t-${p.tone}`} style={{ flexGrow: p.value }} title={`${p.label}: ${p.value}`} /> : null,
      )}
    </span>
  );
}

/** Legend for a Stack: a swatch, the word and the count. */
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
