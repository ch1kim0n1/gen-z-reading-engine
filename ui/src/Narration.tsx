// D01 narration: the panel in a lesson (three ways to listen, with a transcript
// that follows the audio) and the player that stays at the foot of the app.
import { listen } from "@tauri-apps/api/event";
import { BookOpen, Loader2, Pause, Play, RefreshCw, SkipBack, SkipForward, Trash2, X } from "lucide-react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { api, errorText, type AudioLibrary, type Lesson, type Narration, type NarrationMode } from "./api";
import { Cover } from "./App";
import { starts } from "./clips";
import { reducedMotion } from "./Play";
import { player, usePlayerState, useSpoken } from "./player";
import { localVoices, voicePrefs } from "./voice";

const MODES: [NarrationMode, string, string][] = [
  ["exact", "Word for word", "The lesson as written, read in order. Quiz answers stay unread."],
  ["conversation", "One tutor", "A tutor explains the lesson in spoken words. The AI writes the script from this lesson only."],
  ["discussion", "Discussion", "Three invented people, a Guide, a Skeptic and a Learner, talk it through. The AI writes the script from this lesson only."],
];
const modeName = (m: NarrationMode) => MODES.find(([id]) => id === m)![1];
const kind = (n: Narration) => (n.book ? "book text" : modeName(n.mode).toLowerCase());

export const clock = (ms: number) => {
  const s = Math.round(ms / 1000);
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
};
const length = (n: Narration) => n.clips.reduce((sum, c) => sum + c.ms, 0);
const size = (bytes: number) => (bytes < 1e6 ? `${Math.ceil(bytes / 1e3)} KB` : `${(bytes / 1e6).toFixed(bytes < 1e7 ? 1 : 0)} MB`);

export function NarrationPanel({
  bookId,
  chapter,
  concept,
  readFirst,
  lesson,
  unit,
  onSource,
  fail,
  children,
}: {
  bookId: string;
  chapter: number;
  concept: number;
  readFirst: boolean;
  lesson: Lesson;
  unit: string;
  onSource: (page?: number | null, find?: string) => void;
  fail: (e: unknown) => void;
  /** Read aloud at once, saving nothing. */
  children: ReactNode;
}) {
  const [mine, setMine] = useState<Narration[]>([]);
  const [mode, setMode] = useState<NarrationMode>("exact");
  const [making, setMaking] = useState<{ done: number; total: number } | null>(null);
  const p = usePlayerState();
  const alive = useRef(true);
  useEffect(() => {
    alive.current = true;
    const off = listen<{ done: number; total: number }>("narration-progress", (e) => setMaking((m) => m && e.payload));
    return () => {
      alive.current = false;
      off.then((f) => f());
    };
  }, []);
  // A changed lesson makes its recordings out of date, so look again.
  useEffect(() => {
    let live = true;
    api.narrations(bookId, chapter, concept, readFirst).then((all) => {
      if (!live) return;
      setMine(all);
      setMode((m) => (all.some((n) => n.mode === m) ? m : (all[0]?.mode ?? m)));
    }, fail);
    return () => {
      live = false;
    };
  }, [bookId, chapter, concept, readFirst, lesson, fail]);

  const n = mine.find((x) => x.mode === mode);
  const here = !!n && p.n?.id === n.id;
  const make = () => {
    const v = voicePrefs();
    setMaking({ done: 0, total: 0 });
    api
      .narrate(bookId, chapter, concept, readFirst, mode, v.engine, localVoices().find((x) => x.voiceURI === v.voice)?.name ?? "")
      .then((made) => {
        // The recording it replaces is gone, even if the learner left the lesson.
        if (n && player.holds(n.id)) player.load(made);
        if (!alive.current) return;
        setMine((all) => [...all.filter((x) => x.mode !== made.mode), made]);
        player.load(made);
        player.play();
      }, fail)
      .finally(() => alive.current && setMaking(null));
  };
  const play = (clip?: number) => {
    if (!n) return;
    if (!here) player.load(n);
    player.play(clip);
  };
  const about = MODES.find(([id]) => id === mode)![2];
  return (
    <section className="card narration" aria-label="Listen to this lesson">
      <div className="narration-modes" role="radiogroup" aria-label="How to listen">
        {MODES.map(([id, name]) => (
          <button key={id} role="radio" aria-checked={mode === id} className={`chip ${mode === id ? "on" : ""}`} disabled={!!making} onClick={() => setMode(id)}>
            {name}
            {mine.some((x) => x.mode === id) && <span className="muted"> saved</span>}
          </button>
        ))}
      </div>
      <p className="muted small">{about}</p>
      {making ? (
        <p role="status" className="narration-making">
          <Loader2 size={14} className="spin" />{" "}
          {making.total ? `Recording ${making.done} of ${making.total}` : mode === "exact" ? "Starting the voice" : "Writing the script"}
        </p>
      ) : !n ? (
        <div className="row">
          <button className="btn primary" onClick={make}>
            <Play size={13} /> Make the audio
          </button>
          {mode === "exact" && children}
        </div>
      ) : (
        <>
          {n.stale && <p className="stale-note">The lesson changed after this was recorded, so nothing is highlighted while it plays. Make it again to match.</p>}
          <div className="row">
            <button className="btn primary" onClick={() => (here && p.playing ? player.pause() : play())}>
              {here && p.playing ? <Pause size={13} /> : <Play size={13} />} {here && p.playing ? "Pause" : n.clip || n.seconds || (here && (p.clip || p.at)) ? "Continue" : "Play"}
            </button>
            <span className="muted small">{clock(length(n))}</span>
            <button className="btn ghost" onClick={make}>
              <RefreshCw size={13} /> Make again
            </button>
          </div>
          <details className="narration-text">
            <summary>Transcript</summary>
            <ol>
              {n.clips.map((c, i) => (
                <li key={i} className={here && p.clip === i ? "on" : ""} aria-current={here && p.clip === i ? "true" : undefined}>
                  <button className="narration-line" onClick={() => play(i)} aria-label={`Play from: ${c.text}`}>
                    {c.speaker && <strong>{c.speaker}: </strong>}
                    {c.text}
                  </button>
                  {c.evidence && (
                    <button className="badge link" title={`“${c.evidence.text}”`} onClick={() => onSource(c.evidence!.page, c.evidence!.text)}>
                      <BookOpen size={11} /> {c.evidence.page != null ? `${unit} ${c.evidence.page}` : "In the chapter"}
                    </button>
                  )}
                </li>
              ))}
            </ol>
          </details>
        </>
      )}
    </section>
  );
}

/** Marks the lesson part being read, keeps it on screen, and says which step of it is read. */
export function useSpokenPart(bookId: string, chapter: number, concept: number, readFirst: boolean, lesson: Lesson | null) {
  const spoken = useSpoken((n) => n.book_id === bookId && n.chapter === chapter && n.concept === concept && n.read_first === readFirst);
  const [part, item, playing] = spoken.split("/");
  const before = useRef("");
  // A changed lesson no longer matches its recording, with the panel open or not.
  useEffect(() => {
    if (lesson) api.narrations(bookId, chapter, concept, readFirst).then((all) => all.forEach(player.refresh), () => {});
  }, [bookId, chapter, concept, readFirst, lesson]);
  useEffect(() => {
    const el = part ? document.querySelector(`[data-block="${part}"]`) : null;
    if (!el || !lesson) return;
    el.classList.add("speaking");
    // Not when a lesson opens with a narration paused in it.
    if (playing === "true" || (before.current && before.current !== part)) el.scrollIntoView({ behavior: reducedMotion() ? "auto" : "smooth", block: "center" });
    before.current = part;
    return () => el.classList.remove("speaking");
  }, [part, playing, lesson]);
  return { part: part ? Number(part) : null, item: item ? Number(item) : null };
}

const SPEEDS = [0.75, 1, 1.25, 1.5, 1.75, 2];
/** The next speed up, back to the slowest after the fastest. */
const faster = (rate: number) => SPEEDS.find((r) => r > rate) ?? SPEEDS[0];

/** The one player for the whole app. It names its book wherever the learner goes. */
export function MiniPlayer({ onOpen }: { onOpen: (n: Narration) => void }) {
  const p = usePlayerState();
  const n = p.n;
  if (!n) return null;
  const from = starts(n.clips);
  const total = from[from.length - 1];
  const now = Math.min(from[p.clip] + p.at * 1000, total);
  const c = n.clips[p.clip];
  return (
    <aside className="player" aria-label="Audio player">
      <button className="player-source" onClick={() => onOpen(n)} title={n.book ? "Open the audiobook" : "Open this lesson"}>
        <span className="player-cover">
          <Cover bookId={n.book_id} title={n.book_title} />
        </span>
        <span className="player-names">
          <strong>{n.title}</strong>
          <span className="muted">
            {n.book_title}, {kind(n)}
          </span>
        </span>
      </button>
      <div className="player-main">
        <div className="player-buttons">
          <button className="btn ghost icon-btn" aria-label="Back one line" onClick={() => player.seek(p.at > 2 ? from[p.clip] : from[Math.max(0, p.clip - 1)])}>
            <SkipBack size={15} />
          </button>
          <button className="btn primary icon-btn" aria-label={p.playing ? "Pause" : "Play"} onClick={() => (p.playing ? player.pause() : player.play())}>
            {p.playing ? <Pause size={15} /> : <Play size={15} />}
          </button>
          <button className="btn ghost icon-btn" aria-label="Next line" disabled={p.clip + 1 >= n.clips.length} onClick={() => player.seek(from[p.clip + 1])}>
            <SkipForward size={15} />
          </button>
        </div>
        <span className="player-time">{clock(now)}</span>
        <input
          type="range"
          aria-label="Position"
          aria-valuetext={`${clock(now)} of ${clock(total)}`}
          min={0}
          max={total}
          step={1000}
          value={now}
          onChange={(e) => player.seek(Number(e.target.value))}
        />
        <span className="player-time">{clock(total)}</span>
        <button className="btn ghost player-speed" aria-label={`Speed ${p.rate}x, press for ${faster(p.rate)}x`} title="Change the speed" onClick={() => player.rate(faster(p.rate))}>
          {p.rate}x
        </button>
        <button className="btn ghost icon-btn" aria-label="Close the player" onClick={player.close}>
          <X size={15} />
        </button>
      </div>
      <p className="player-line">
        {c?.speaker && <strong>{c.speaker}: </strong>}
        {c?.text}
      </p>
    </aside>
  );
}

/** Settings: the saved audio, the space it takes and the limit on it. */
export function AudioStorage() {
  const [lib, setLib] = useState<AudioLibrary | null>(null);
  const [limit, setLimit] = useState("");
  const [problem, setProblem] = useState<string | null>(null);
  const [asking, setAsking] = useState<string | null>(null);
  const say = (e: unknown) => setProblem(errorText(e));
  const load = () =>
    api.audioLibrary().then((l) => {
      setLib(l);
      setLimit(String(l.limit_mb));
    }, say);
  useEffect(() => {
    load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  if (!lib) return problem ? <p className="problem">{problem}</p> : null;
  const remove = (n: Narration) =>
    api.deleteNarration(n.id).then(() => {
      setAsking(null);
      if (player.holds(n.id)) player.close();
      return load();
    }, say);
  return (
    <section className="setting">
      <strong>Saved audio</strong>
      <p className="muted small">
        {lib.items.length === 0
          ? "Nothing saved yet. Press Listen in a lesson to make audio that stays on this computer."
          : `${lib.items.length} saved, ${size(lib.bytes)} of ${lib.limit_mb} MB. Nothing is deleted on its own: at the limit, new audio is refused.`}
      </p>
      {problem && <p className="problem">{problem}</p>}
      <form
        className="row"
        onSubmit={(e) => {
          e.preventDefault();
          setProblem(null);
          api.saveAudioLimit(Number(limit)).then(load, say);
        }}
      >
        <label className="field">
          <span>Most space to use (MB)</span>
          <input type="number" min={10} max={100000} value={limit} onChange={(e) => setLimit(e.target.value)} />
        </label>
        <button className="btn" disabled={limit === String(lib.limit_mb)}>
          Save limit
        </button>
      </form>
      {lib.items.length > 0 && (
        <ul className="audio-list">
          {lib.items.map((n) => (
            <li key={n.id}>
              <span>
                {n.title}
                <span className="muted small">
                  {n.book_title}, {kind(n)}, {clock(length(n))}
                  {n.stale ? ", the lesson changed since" : ""}
                </span>
              </span>
              {asking === n.id ? (
                <span className="row">
                  <button className="btn" onClick={() => remove(n)}>
                    Delete this audio
                  </button>
                  <button className="btn ghost" onClick={() => setAsking(null)}>
                    Keep it
                  </button>
                </span>
              ) : (
                <button className="btn ghost icon-btn" aria-label={`Delete the audio of ${n.title}, ${kind(n)}`} onClick={() => setAsking(n.id)}>
                  <Trash2 size={14} />
                </button>
              )}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
