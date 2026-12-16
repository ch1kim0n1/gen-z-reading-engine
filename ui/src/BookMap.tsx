import { Maximize, Minus, Plus, RefreshCw, Sparkles } from "lucide-react";
import { useEffect, useRef, useState, type PointerEvent as ReactPointerEvent, type WheelEvent } from "react";
import { Thinking } from "./App";
import { api, useProgress, type BookMap as Map } from "./api";

const COL = 300; // column spacing
const ROW = 84; // concept spacing
const W = 220; // node width
const H = 56; // node height
const TOP = 70; // room for chapter titles

/**
 * Every mapped concept in the book, one column per chapter, with the links
 * between ideas. Green = complete, yellow = read with quizzes left, dim = not
 * started. Drag to pan, scroll to zoom, click a concept to open its lesson.
 */
export function BookMap({
  bookId,
  onLesson,
  fail,
}: {
  bookId: string;
  onLesson: (chapter: number, concept: number) => void;
  fail: (e: unknown) => void;
}) {
  const [map, setMap] = useState<Map | null>(null);
  const [building, setBuilding] = useState(false);
  const [progress] = useProgress(bookId);
  const [view, setView] = useState({ x: 40, y: 20, k: 1 });
  const [hover, setHover] = useState<string | null>(null);
  const drag = useRef<{ x: number; y: number; moved: boolean } | null>(null);
  const box = useRef<SVGSVGElement>(null);

  useEffect(() => {
    api.bookMap(bookId, false).then(setMap, fail);
  }, [bookId, fail]);

  const build = async () => {
    setBuilding(true);
    try {
      setMap(await api.bookMap(bookId, true));
    } catch (e) {
      fail(e);
    }
    setBuilding(false);
  };

  if (!map) return <div className="reader-loading">Loading the map…</div>;
  if (building)
    return (
      <Thinking
        title="Connecting the ideas across the book…"
        tip="The AI reads every mapped concept and finds where one idea builds on, causes or contrasts with another."
      />
    );

  const column = new globalThis.Map(map.chapters.map(([index], col) => [index, col]));
  const pos = new globalThis.Map(
    map.nodes.map((n) => [n.id, { x: column.get(n.chapter)! * COL, y: TOP + n.concept * ROW }]),
  );
  const status = (chapter: number, concept: number) => {
    const key = `${chapter}/${concept}`;
    return progress?.passed.includes(key) ? "done" : progress?.done.includes(key) ? "pending" : "";
  };
  const width = Math.max(1, map.chapters.length) * COL;
  const height = TOP + Math.max(1, ...map.nodes.map((n) => n.concept + 1)) * ROW;

  const fit = () => {
    const r = box.current?.getBoundingClientRect();
    if (!r) return;
    const k = Math.min(1.4, Math.max(0.2, Math.min((r.width - 80) / width, (r.height - 40) / height)));
    setView({ x: 40, y: 20, k });
  };
  const zoom = (factor: number, cx?: number, cy?: number) =>
    setView((v) => {
      const r = box.current!.getBoundingClientRect();
      const px = cx ?? r.width / 2;
      const py = cy ?? r.height / 2;
      const k = Math.min(3, Math.max(0.2, v.k * factor));
      return { k, x: px - ((px - v.x) * k) / v.k, y: py - ((py - v.y) * k) / v.k };
    });
  const wheel = (e: WheelEvent) => {
    const r = box.current!.getBoundingClientRect();
    zoom(e.deltaY < 0 ? 1.12 : 1 / 1.12, e.clientX - r.left, e.clientY - r.top);
  };
  const down = (e: ReactPointerEvent) => {
    drag.current = { x: e.clientX, y: e.clientY, moved: false };
  };
  const move = (e: ReactPointerEvent) => {
    const d = drag.current;
    if (!d || e.buttons !== 1) return;
    const dx = e.clientX - d.x;
    const dy = e.clientY - d.y;
    if (!d.moved && Math.abs(dx) + Math.abs(dy) < 4) return;
    if (!d.moved) (e.currentTarget as Element).setPointerCapture(e.pointerId);
    d.moved = true;
    d.x = e.clientX;
    d.y = e.clientY;
    setView((v) => ({ ...v, x: v.x + dx, y: v.y + dy }));
  };
  const near = (id: string) =>
    hover === id || map.links.some((l) => (l.from === hover && l.to === id) || (l.to === hover && l.from === id));
  const hovered = map.links.filter((l) => l.from === hover || l.to === hover);
  const title = (id: string) => map.nodes.find((n) => n.id === id)?.title ?? id;

  return (
    <div className="map-view">
      <div className="map-bar">
        <div>
          <span className="eyebrow">Book map</span>
          <h2>How the ideas connect</h2>
        </div>
        <div className="map-legend">
          <span className="dot done" /> Complete <span className="dot pending" /> Quizzes left{" "}
          <span className="dot" /> Not started
        </div>
        <div className="reader-tools">
          {map.nodes.length > 1 && (
            <button className={`btn ${map.stale ? "primary" : "ghost"}`} onClick={build}>
              {map.links.length ? <RefreshCw size={13} /> : <Sparkles size={13} />}
              {map.links.length ? (map.stale ? "Update links" : "Rebuild links") : "Find connections"}
            </button>
          )}
          <button className="btn ghost icon-btn" aria-label="Zoom out" onClick={() => zoom(1 / 1.25)}>
            <Minus size={15} />
          </button>
          <button className="btn ghost icon-btn" aria-label="Zoom in" onClick={() => zoom(1.25)}>
            <Plus size={15} />
          </button>
          <button className="btn ghost icon-btn" aria-label="Fit to screen" onClick={fit}>
            <Maximize size={15} />
          </button>
        </div>
      </div>

      {map.nodes.length === 0 ? (
        <p className="map-empty muted">Map a chapter first. Its concepts appear here, and links between chapters once two are mapped.</p>
      ) : (
        <svg
          ref={box}
          className="map-canvas"
          onWheel={wheel}
          onPointerDown={down}
          onPointerMove={move}
          onPointerUp={() => setTimeout(() => (drag.current = null))}
        >
          <defs>
            <marker id="arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto">
              <path d="M0,0 L10,5 L0,10 z" className="map-arrow" />
            </marker>
          </defs>
          <g transform={`translate(${view.x} ${view.y}) scale(${view.k})`}>
            {map.chapters.map(([index, name], col) => (
              <text key={index} x={col * COL} y={24} className="map-chapter">
                {`${index + 1}. ${name}`.slice(0, 34)}
              </text>
            ))}
            {map.links.map((l) => {
              const a = pos.get(l.from)!;
              const b = pos.get(l.to)!;
              const same = a.x === b.x;
              // Same chapter: bow out to the right. Else: from right edge to left edge.
              const [x1, y1] = [a.x + W, a.y + H / 2];
              const [x2, y2] = same ? [b.x + W, b.y + H / 2] : b.x > a.x ? [b.x, b.y + H / 2] : [b.x + W, b.y + H / 2];
              const bow = same ? 60 + Math.abs(y2 - y1) / 4 : (x2 - x1) / 2;
              const d = `M${x1},${y1} C${x1 + bow},${y1} ${x2 + (same ? bow : -bow)},${y2} ${x2},${y2}`;
              const lit = hover !== null && (l.from === hover || l.to === hover);
              return (
                <path
                  key={`${l.from}>${l.to}`}
                  d={d}
                  className={`map-link ${lit ? "lit" : hover ? "faded" : ""}`}
                  markerEnd="url(#arrow)"
                >
                  <title>{`${title(l.from)} → ${title(l.to)}: ${l.why}`}</title>
                </path>
              );
            })}
            {map.nodes.map((n) => {
              const p = pos.get(n.id)!;
              return (
                <g
                  key={n.id}
                  transform={`translate(${p.x} ${p.y})`}
                  className={`map-node ${status(n.chapter, n.concept)} ${hover && !near(n.id) ? "faded" : ""}`}
                  role="button"
                  tabIndex={0}
                  aria-label={`${n.title}. Open the lesson`}
                  onPointerEnter={() => setHover(n.id)}
                  onPointerLeave={() => setHover(null)}
                  onFocus={() => setHover(n.id)}
                  onBlur={() => setHover(null)}
                  onClick={() => !drag.current?.moved && onLesson(n.chapter, n.concept)}
                  onKeyDown={(e) => e.key === "Enter" && onLesson(n.chapter, n.concept)}
                >
                  <rect width={W} height={H} rx={12} />
                  <foreignObject x={10} y={6} width={W - 20} height={H - 12}>
                    <div className="map-label">{n.title}</div>
                  </foreignObject>
                </g>
              );
            })}
          </g>
        </svg>
      )}

      {hovered.length > 0 && (
        <div className="map-info glass" aria-live="polite">
          <strong>{title(hover!)}</strong>
          {hovered.map((l) => (
            <div key={`${l.from}>${l.to}`} className="map-info-row">
              {l.from === hover ? "→ " + title(l.to) : "← " + title(l.from)}
              <span className="muted"> · {l.why}</span>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
