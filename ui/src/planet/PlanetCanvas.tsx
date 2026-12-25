import { Maximize, Minus, Plus, RotateCcw } from "lucide-react";
import { useEffect, useImperativeHandle, useMemo, useRef, useState, type Ref } from "react";
import type { PlanetDetail } from "../api";
import { reducedMotion } from "../Play";
import { drawFlat, type Spot } from "./flat";
import { IN_ORBIT, relationText } from "./links";
import { LANDMARK_INFO } from "./names";
import { createWorld, type Quality, type Seen, type Target, type View, type World } from "./scene";

export type Drawing = "auto" | "standard" | "low" | "flat";
const DRAWING = "planetDrawing";
export const DRAWINGS: [Drawing, string][] = [["auto", "Auto"], ["standard", "Standard"], ["low", "Less detail"], ["flat", "Still picture"]];

/** Where each world was left, and how it looked: for coming back while the app is open. Not saved. */
const left = new Map<string, { view: View; seen: Seen }>();
window.addEventListener("history-deleted", () => left.clear());

export type Turn = { select: (t: Target | null) => void };

/** The world itself. The page beside it can do everything this can. */
export default function PlanetCanvas({
  detail,
  hue,
  picked,
  onPick,
  ref,
}: {
  detail: PlanetDetail;
  hue: number;
  picked: Target | null;
  onPick: (t: Target | null) => void;
  ref?: Ref<Turn>;
}) {
  const host = useRef<HTMLDivElement>(null);
  const world = useRef<World | null>(null);
  const labels = useRef(new Map<string, HTMLElement>());
  const pick = useRef(onPick);
  pick.current = onPick;
  const chosen = useRef(picked);
  chosen.current = picked;
  const [drawing, setDrawing] = useState<Drawing>(() => {
    const saved = localStorage.getItem(DRAWING) as Drawing | null;
    return DRAWINGS.some(([d]) => d === saved) ? saved! : "auto";
  });
  const [slow, setSlow] = useState(false);
  // Why there is no 3D, when it was asked for.
  const [broken, setBroken] = useState<"missing" | "lost" | null>(null);
  const [hint, setHint] = useState(() => !localStorage.getItem("planetHint"));
  const touched = useRef(() => {});
  touched.current = () => {
    if (!hint) return;
    localStorage.setItem("planetHint", "1");
    setHint(false);
  };
  const quality: Quality = drawing === "low" || (drawing === "auto" && slow) ? "low" : "standard";
  const flat = drawing === "flat" || broken !== null;

  // Only what is drawn: a new count of the same material does not build the world again.
  const drawn = useMemo(
    () => JSON.stringify([detail.seed, detail.family, detail.stage, detail.rich, detail.review_suggested, detail.inventory.map((i) => i.populated), detail.connections.slice(0, IN_ORBIT)]),
    [detail],
  );
  useEffect(() => {
    if (flat || !host.current) return;
    const box = host.current;
    // A new canvas each time: one whose context was given back cannot draw again.
    const canvas = document.createElement("canvas");
    canvas.setAttribute("aria-hidden", "true");
    const before = left.get(detail.id);
    const seen: Seen = { stage: detail.stage, built: detail.inventory.filter((i) => i.populated || i.landmark === "library").map((i) => i.landmark) };
    let made: World;
    box.prepend(canvas);
    try {
      made = createWorld(canvas, {
        detail,
        hue,
        quality,
        moves: () => !reducedMotion(),
        view: before?.view ?? null,
        before: before?.seen ?? null,
        labels: labels.current,
        onPick: (t) => (touched.current(), pick.current(t)),
        onTouched: () => touched.current(),
        onLost: () => setBroken("lost"),
        onSlow: () => setSlow(true),
      });
    } catch {
      canvas.remove();
      return setBroken("missing");
    }
    world.current = made;
    if (chosen.current) made.select(chosen.current, false);
    return () => {
      left.set(detail.id, { view: made.view(), seen });
      world.current = null;
      made.dispose();
      canvas.remove();
    };
    // `drawn` stands for the parts of `detail` that are drawn.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [drawn, hue, quality, flat]);

  useImperativeHandle(ref, () => ({ select: (t) => world.current?.select(t, true) }), []);
  useEffect(() => world.current?.select(picked, false), [picked]);

  const still = useRef<HTMLCanvasElement>(null);
  const [spots, setSpots] = useState<Spot[]>([]);
  useEffect(() => {
    if (flat && still.current) setSpots(drawFlat(still.current, detail, 420));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [flat, drawn]);

  const key = (e: React.KeyboardEvent) => {
    if (e.target !== e.currentTarget || e.ctrlKey || e.metaKey || e.altKey) return;
    const w = world.current;
    const act: Record<string, () => void> = {
      ArrowLeft: () => w?.turnBy(0.16, 0),
      ArrowRight: () => w?.turnBy(-0.16, 0),
      ArrowUp: () => w?.turnBy(0, 0.14),
      ArrowDown: () => w?.turnBy(0, -0.14),
      "+": () => w?.zoomBy(0.85),
      "=": () => w?.zoomBy(0.85),
      "-": () => w?.zoomBy(1 / 0.85),
      "0": () => w?.reset(),
    };
    if (!act[e.key]) return;
    e.preventDefault();
    touched.current();
    act[e.key]();
  };
  const label = (id: string) => (el: HTMLElement | null) => void (el ? labels.current.set(id, el) : labels.current.delete(id));
  const isPicked = (id: string) => !!picked && ("landmark" in picked ? picked.landmark : picked.world) === id;

  return (
    <div className="planet-stage">
      {flat ? (
        <div className="planet-flat">
          <div>
            <canvas ref={still} aria-hidden="true" />
            {spots.map((s) => (
              <button
                key={s.landmark}
                className={`planet-pin ${isPicked(s.landmark) ? "on" : ""}`}
                style={{ left: `${s.x * 100}%`, top: `${s.y * 100}%` }}
                onClick={() => onPick({ landmark: s.landmark })}
              >
                {LANDMARK_INFO[s.landmark].name}
              </button>
            ))}
          </div>
          {broken && (
            <p role="status">
              {broken === "lost" ? "The 3D view stopped." : "This computer can't draw the 3D view right now."} Everything on this world is in the list.{" "}
              <button className="link-btn inline" onClick={() => setBroken(null)}>
                Try 3D again
              </button>
            </p>
          )}
        </div>
      ) : (
        <div
          ref={host}
          className="planet-3d"
          tabIndex={0}
          role="application"
          aria-label={`The world of ${detail.title}. Arrow keys turn it, plus and minus zoom, zero resets. Its landmarks are in the list that follows.`}
          onKeyDown={key}
        >
          <div className="planet-labels" aria-hidden="true">
            {detail.inventory.map((i) => (
              <span key={i.landmark} ref={label(i.landmark)} className={isPicked(i.landmark) ? "on" : ""}>
                {LANDMARK_INFO[i.landmark].name}
              </span>
            ))}
            {detail.connections.slice(0, IN_ORBIT).map((c) => (
              <span key={c.id} ref={label(c.id)} className={`world ${isPicked(c.id) ? "on" : ""}`} title={relationText(c)}>
                {c.title.length > 26 ? `${c.title.slice(0, 24)}…` : c.title}
              </span>
            ))}
          </div>
        </div>
      )}
      <div className="planet-controls" role="group" aria-label="View">
        {!flat && (
          <>
            <button className="btn icon-btn" aria-label="Zoom out" onClick={() => world.current?.zoomBy(1 / 0.8)}>
              <Minus size={15} />
            </button>
            <button className="btn icon-btn" aria-label="Zoom in" onClick={() => world.current?.zoomBy(0.8)}>
              <Plus size={15} />
            </button>
            <button className="btn" onClick={() => world.current?.reset()}>
              <RotateCcw size={13} /> Reset view
            </button>
          </>
        )}
        <label className="planet-drawing">
          <Maximize size={13} aria-hidden />
          <span className="sr-only">Drawing</span>
          <select
            value={drawing}
            onChange={(e) => {
              const next = e.target.value as Drawing;
              localStorage.setItem(DRAWING, next);
              setSlow(false);
              setBroken(null);
              setDrawing(next);
            }}
          >
            {DRAWINGS.map(([id, name]) => (
              <option key={id} value={id}>
                {name}
              </option>
            ))}
          </select>
        </label>
      </div>
      {hint && !flat && <p className="planet-hint">Drag to turn. Select a landmark to see what is there.</p>}
    </div>
  );
}
