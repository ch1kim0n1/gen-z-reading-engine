import { Pause, Play as PlayIcon, RotateCcw } from "lucide-react";
import { createContext, useContext, useEffect, useRef, useState } from "react";
import type { MotionConfigProps } from "motion/react";

/*
 * V02: educational animations the learner controls. A step-based figure
 * (steps, timeline, flowchart) can play itself one step at a time; the
 * learner can pause, restart, change speed or step by hand at any point.
 * Reduced motion (the system setting or Settings > Motion) keeps the
 * stepping but drops movement: CSS and MotionConfig make changes instant.
 */

export type MotionPref = "system" | "reduce" | "full";

/** True when movement should be dropped: the app setting, or the system one under "system". */
export function reducedMotion(pref: MotionPref = motionPref()): boolean {
  if (pref === "reduce") return true;
  if (pref === "full") return false;
  return typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
}

export function motionPref(): MotionPref {
  const v = typeof document === "undefined" ? null : document.documentElement.dataset.motion;
  return v === "reduce" || v === "full" ? v : "system";
}

/** For <MotionConfig>: follows Reading settings > Motion, and re-renders when it changes. */
export function useMotionSetting(): MotionConfigProps["reducedMotion"] {
  const [reduce, setReduce] = useState(motionPref() === "reduce");
  useEffect(() => {
    const on = () => setReduce(motionPref() === "reduce");
    window.addEventListener("motionpref", on);
    return () => window.removeEventListener("motionpref", on);
  }, []);
  return reduce ? "always" : "user";
}

const SPEEDS = [0.5, 1, 2];
/** Milliseconds a step stays on screen at speed 1. */
export const STEP_MS = 2400;

/** The step, event or box the narration is reading in this lesson part, if any. */
export const SpokenItem = createContext<number | null>(null);

/**
 * Autoplay over `count` steps. `at` and `go` are the figure's own step
 * state, so manual stepping and playback never disagree. Narration moves the
 * figure too; `place` finds the step of an item when the figure orders them
 * its own way (-1 when it is not on show).
 */
export function usePlayer(count: number, at: number, go: (i: number) => void, place: (item: number) => number = (i) => i) {
  const [playing, setPlaying] = useState(false);
  const [speed, setSpeed] = useState(1);
  // The latest `go`, so a new function each render does not restart the timer.
  const step = useRef(go);
  step.current = go;
  const spoken = useContext(SpokenItem);
  useEffect(() => {
    const i = spoken === null ? -1 : place(spoken);
    if (i < 0 || i >= count) return;
    setPlaying(false);
    step.current(i);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [spoken]);
  useEffect(() => {
    if (!playing) return;
    if (at >= count - 1) return setPlaying(false);
    const t = window.setTimeout(() => step.current(at + 1), STEP_MS / speed);
    return () => window.clearTimeout(t);
  }, [playing, at, count, speed]);
  return {
    playing,
    speed,
    toggle: () => {
      // Playing from the last step, or with nothing picked yet (at -1), starts at the first.
      if (!playing && (at < 0 || at >= count - 1)) go(0);
      setPlaying(!playing);
    },
    restart: () => (go(0), setPlaying(true)),
    stop: () => setPlaying(false),
    setSpeed,
  };
}

export function PlayControls({ player, label }: { player: ReturnType<typeof usePlayer>; label: string }) {
  return (
    <div className="play-controls" role="group" aria-label={`Play ${label}`}>
      <button
        className="btn ghost icon-btn"
        onClick={player.toggle}
        aria-label={player.playing ? "Pause" : "Play"}
        title={player.playing ? "Pause" : "Play step by step"}
      >
        {player.playing ? <Pause size={14} /> : <PlayIcon size={14} />}
      </button>
      <button
        className="btn ghost icon-btn"
        onClick={player.restart}
        aria-label="Play from the start"
        title="Play from the start"
      >
        <RotateCcw size={13} />
      </button>
      <select aria-label="Playback speed" value={player.speed} onChange={(e) => player.setSpeed(Number(e.target.value))}>
        {SPEEDS.map((s) => (
          <option key={s} value={s}>
            {s}x
          </option>
        ))}
      </select>
    </div>
  );
}
