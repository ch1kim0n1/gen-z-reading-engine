// A whole book to listen to: each chapter's own text, and the lessons made from
// it, read with a voice on this computer. Recordings are made one at a time.
import Help from "./Help";
import { listen } from "@tauri-apps/api/event";
import { Download, Loader2, Pause, Play, RefreshCw, Square } from "lucide-react";
import { useCallback, useEffect, useState, useSyncExternalStore } from "react";
import { api, type ModelProgress, type Narration, type Outline, type VoiceModel } from "./api";
import { player, usePlayerState } from "./player";
import { localVoices, utterance, voicePrefs } from "./voice";

// The run of recordings goes on while the learner is on other pages.
type Job = { bookId: string; what: string; stop: boolean } | null;
let job: Job = null;
const watchers = new Set<() => void>();
const setJob = (next: Job) => {
  job = next;
  watchers.forEach((f) => f());
};
/** Read through a call: the Stop button changes it while a run waits. */
const current = (): Job => job;
const useJob = () =>
  useSyncExternalStore(
    (f) => (watchers.add(f), () => watchers.delete(f)),
    () => job,
  );

type Step = [what: string, make: () => Promise<unknown>];
async function run(bookId: string, steps: Step[], fail: (e: unknown) => void) {
  if (job || !steps.length) return;
  try {
    for (const [what, make] of steps) {
      if (current()?.stop) break;
      setJob({ bookId, what, stop: false });
      await make();
    }
  } catch (e) {
    fail(e);
  } finally {
    setJob(null);
  }
}

const systemVoice = () => localVoices().find((x) => x.voiceURI === voicePrefs().voice)?.name ?? "";
/** The natural voice the app offers: it runs on this computer. */
const NATURAL = "kokoro-en";
/** Kokoro's speakers, in the model's own order. */
const SPEAKERS = ["Default, American woman", "Bella, American woman", "Nicole, American woman", "Sarah, American woman", "Sky, American woman", "Adam, American man", "Michael, American man", "Emma, British woman", "Isabella, British woman", "George, British man", "Lewis, British man"];
/** The system voice and saved files need what macOS and Windows bring with them. */
const NATIVE = /Mac|Windows/.test(navigator.userAgent);
const SAMPLE = "This is how I will read your book to you.";
/** The voice for a book: the one picked, else a natural one if there is one. */
const readers = (all: VoiceModel[]) => all.filter((m) => m.kind === "tts" && m.installed);
const pickVoice = (tts: VoiceModel[], picked: string | null) => {
  if (picked === "" || tts.some((m) => m.id === picked)) return picked!;
  const chosen = voicePrefs().engine;
  return [chosen, NATURAL, "kokoro-multi"].find((id) => tts.some((m) => m.id === id)) ?? tts[0]?.id ?? "";
};
/** Book order: each chapter's text, then its lessons. */
const inOrder = (a: Narration, b: Narration) => a.chapter - b.chapter || Number(b.book) - Number(a.book) || a.concept - b.concept;

export default function Audiobook({ bookId, fail }: { bookId: string; fail: (e: unknown) => void }) {
  const [outline, setOutline] = useState<Outline | null>(null);
  const [made, setMade] = useState<Narration[]>([]);
  const [lessons, setLessons] = useState<Record<number, (boolean | null)[]>>({});
  const [part, setPart] = useState<{ done: number; total: number } | null>(null);
  const [saved, setSaved] = useState("");
  const [saving, setSaving] = useState(false);
  const [models, setModels] = useState<VoiceModel[]>([]);
  const [picked, setPicked] = useState<string | null>(() => localStorage.getItem("audiobook-voice"));
  const [speaker, setSpeaker] = useState(() => Number(localStorage.getItem("audiobook-speaker")) || 0);
  const [hearing, setHearing] = useState(false);
  const [getting, setGetting] = useState<number | null>(null);
  const now = useJob();
  const p = usePlayerState();

  const load = useCallback(async () => {
    const [o, library] = await Promise.all([api.outline(bookId), api.audioLibrary()]);
    setOutline(o);
    const mine = library.items.filter((n) => n.book_id === bookId && n.mode === "exact").sort(inOrder);
    player.follow(mine);
    setMade(mine);
    const found = await Promise.all(o.chapters.filter((c) => c.concepts).map(async (c) => [c.index, await api.lessonForms(bookId, c.index)] as const));
    setLessons(Object.fromEntries(found));
  }, [bookId]);
  // Again after each recording of a run, and when the run ends.
  useEffect(() => {
    setPart(null);
    load().catch(fail);
  }, [load, now?.what, fail]);
  useEffect(() => {
    const off = listen<{ done: number; total: number }>("narration-progress", (e) => setPart(e.payload));
    return () => void off.then((f) => f());
  }, []);
  const loadModels = useCallback(() => api.voiceModels().then(setModels, () => {}), []);
  useEffect(() => {
    loadModels();
    const off = listen<ModelProgress>("model-progress", (e) => {
      if (e.payload.id === NATURAL) setGetting(e.payload.total ? e.payload.done / e.payload.total : 0);
    });
    return () => void off.then((f) => f());
  }, [loadModels]);
  if (!outline) return null;

  const tts = readers(models);
  const engine = pickVoice(tts, picked);
  const voice = (): [string, string] => [engine, !engine ? systemVoice() : engine === NATURAL ? String(speaker) : ""];
  const choose = (value: string) => {
    const [id, n = "0"] = value.split(":");
    localStorage.setItem("audiobook-voice", id);
    localStorage.setItem("audiobook-speaker", n);
    setPicked(id);
    setSpeaker(Number(n));
  };
  const hear = () => {
    player.pause();
    if (!engine) {
      speechSynthesis.cancel();
      return speechSynthesis.speak(utterance(SAMPLE));
    }
    setHearing(true);
    api
      .speak(engine, SAMPLE, 1, engine === NATURAL ? speaker : 0)
      .then((url) => new Audio(url).play())
      .catch(fail)
      .finally(() => setHearing(false));
  };
  const natural = models.find((m) => m.id === NATURAL);
  const getNatural = () => {
    setGetting(0);
    api
      .downloadModel(NATURAL)
      .then(() => choose(NATURAL), fail)
      .finally(() => {
        setGetting(null);
        loadModels();
      });
  };
  const bookAudio = (chapter: number) => made.find((n) => n.book && n.chapter === chapter);
  const lessonAudio = (chapter: number) => made.filter((n) => !n.book && n.chapter === chapter);
  /** A new recording takes the place of the old one in the player too. */
  const replace = (old: Narration | undefined, next: Narration) => {
    if (old && player.holds(old.id)) player.load(next);
  };
  const readText = (chapter: number, title: string): Step => [title, async () => replace(bookAudio(chapter), await api.narrateChapter(bookId, chapter, ...voice()))];
  /** Lessons that have no audio yet; with `write`, also the ones not written. */
  const readLessons = (chapter: number, write: boolean): Step[] =>
    (lessons[chapter] ?? []).flatMap((form, concept): Step[] => {
      if (made.some((n) => !n.book && n.chapter === chapter && n.concept === concept && !n.stale)) return [];
      if (form === null && !write) return [];
      return [
        [
          `${form === null ? "Writing and reading lesson" : "Lesson"} ${chapter + 1}.${concept + 1}`,
          async () => {
            if (form === null) await api.lesson(bookId, chapter, concept);
            const old = made.find((n) => !n.book && n.chapter === chapter && n.concept === concept && n.read_first === !!form);
            replace(old, await api.narrate(bookId, chapter, concept, !!form, "exact", ...voice()));
          },
        ],
      ];
    });
  const missing = outline.text_gone ? [] : outline.chapters.filter((c) => c.teachable && !bookAudio(c.index));
  const everything: Step[] = [...missing.map((c) => readText(c.index, c.title)), ...outline.chapters.flatMap((c) => readLessons(c.index, false))];

  const play = (n: Narration) => {
    if (player.holds(n.id)) return p.playing ? player.pause() : player.play();
    // Read again: the place saved since this page loaded.
    api.audioLibrary().then((library) => {
      player.load(library.items.find((x) => x.id === n.id) ?? n, made);
      player.play();
    }, fail);
  };
  const listenButton = (n: Narration, label: string) => (
    <button className="btn" key={n.id} onClick={() => play(n)}>
      {player.holds(n.id) && p.playing ? <Pause size={13} /> : <Play size={13} />} {label}
    </button>
  );
  const save = () => {
    setSaving(true);
    setSaved("");
    api
      .exportAudiobook(bookId)
      .then((folder) => folder && setSaved(folder), fail)
      .finally(() => setSaving(false));
  };
  const busy = !!now || saving;

  return (
    <div className="audiobook">
      <h1>Listen to {outline.title} <Help of="audiobook" /></h1>
      <p className="muted">
        A voice on this computer reads the book and your lessons, so their text is not sent anywhere. A whole book can take hours to make. You can stop and go on later. Writing a lesson that does not exist yet uses your AI model, and a cloud model may cost money.
      </p>
      <div className="row">
        <label className="row">
          Voice
          <select value={engine === NATURAL ? `${engine}:${speaker}` : engine} disabled={busy} onChange={(e) => choose(e.target.value)}>
            {tts.flatMap((m) =>
              m.id === NATURAL
                ? SPEAKERS.map((name, n) => (
                    <option key={`${m.id}:${n}`} value={`${m.id}:${n}`}>
                      {m.name}: {name}
                    </option>
                  ))
                : [
                    <option key={m.id} value={m.id}>
                      {m.name}
                    </option>,
                  ],
            )}
            <option value="">{NATIVE ? "This computer's own voice" : "Download a voice first"}</option>
          </select>
        </label>
        <button className="btn ghost" disabled={hearing || (!NATIVE && !engine)} onClick={hear}>
          {hearing ? <Loader2 size={13} className="spin" /> : <Play size={13} />} Hear it
        </button>
        {natural && !natural.installed && (
          <button className="btn" disabled={getting !== null} onClick={getNatural}>
            {getting === null ? (
              <>
                <Download size={13} /> Get a natural voice ({Math.round(natural.download / 1e6)} MB)
              </>
            ) : (
              <>
                <Loader2 size={13} className="spin" /> Downloading, {Math.round(getting * 100)}%
              </>
            )}
          </button>
        )}
      </div>
      <div className="row">
        <button className="btn primary" disabled={busy || !everything.length} onClick={() => run(bookId, everything, fail)}>
          Make the whole audiobook
        </button>
        {NATIVE && (
          <button className="btn" disabled={busy || !made.length} onClick={save}>
            {saving ? <Loader2 size={13} className="spin" /> : <Download size={13} />} Save as files
          </button>
        )}
      </div>
      {NATIVE && <p className="muted small">Saved files play in other apps and are not encrypted.</p>}
      {saved && <p role="status">Saved to {saved}</p>}
      {now && (
        <div className="row" role="status">
          <Loader2 size={14} className="spin" />
          <span>
            {now.bookId === bookId ? now.what : "Another book"}
            {part?.total ? `, ${part.done} of ${part.total}` : ""}
          </span>
          <button className="btn ghost" disabled={now.stop} onClick={() => setJob({ ...now, stop: true })}>
            <Square size={13} /> {now.stop ? "Stopping after this one" : "Stop"}
          </button>
        </div>
      )}
      <ol className="audio-list">
        {outline.chapters.map((c) => {
          const text = bookAudio(c.index);
          const read = lessonAudio(c.index);
          const toRead = readLessons(c.index, false);
          const toWrite = readLessons(c.index, true);
          return (
            <li key={c.index}>
              <span>
                {c.index + 1}. {c.title}
                {c.concepts > 0 && (
                  <span className="muted small">
                    {new Set(read.map((n) => n.concept)).size} of {c.concepts} lessons recorded
                  </span>
                )}
              </span>
              <span className="row">
                {text && listenButton(text, "Book text")}
                {text && !outline.text_gone && (
                  <button className="btn ghost icon-btn" aria-label={`Read ${c.title} again with this voice`} title="Read again with this voice" disabled={busy} onClick={() => run(bookId, [readText(c.index, c.title)], fail)}>
                    <RefreshCw size={13} />
                  </button>
                )}
                {!text && !outline.text_gone && (
                      <button className="btn ghost" disabled={busy} onClick={() => run(bookId, [readText(c.index, c.title)], fail)}>
                        Read the text
                      </button>
                    )}
                {read.length > 0 && listenButton(read[0], "Lessons")}
                {toRead.length > 0 && (
                  <button className="btn ghost" disabled={busy} onClick={() => run(bookId, toRead, fail)}>
                    Read {toRead.length} {toRead.length === 1 ? "lesson" : "lessons"}
                  </button>
                )}
                {toWrite.length > toRead.length && (
                  <button className="btn ghost" disabled={busy} onClick={() => run(bookId, toWrite, fail)}>
                    Write and read {toWrite.length - toRead.length} more
                  </button>
                )}
              </span>
            </li>
          );
        })}
      </ol>
    </div>
  );
}
