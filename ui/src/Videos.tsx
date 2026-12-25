// D02: parts of YouTube videos for a concept. Suggested ones wait for the
// learner's answer; accepted ones stay with the lesson and say when they are gone.
import { Check, Film, Loader2, Play, Search, Trash2, X } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { api, errorText, type AttachedVideo, type VideoSegment } from "./api";
import { clock } from "./Narration";
import { OutsideGate, OutsidePicture, PageLink } from "./Outside";
import { KEYCHAIN } from "./os";

const at = (s: VideoSegment) => `https://www.youtube.com/watch?v=${s.video}&t=${s.start}s`;
const span = (s: VideoSegment) =>
  s.start === 0 && !s.chapter ? (s.end ? `Whole video, ${clock(s.end * 1000)}` : "From the start") : `${clock(s.start * 1000)}${s.end ? ` to ${clock(s.end * 1000)}` : " on"}`;

function About({ s }: { s: VideoSegment }) {
  return (
    <>
      <h4>{s.chapter ?? s.title}</h4>
      <p className="muted small">
        {s.chapter && `${s.title}, `}
        {s.channel}
        {s.published && `, ${s.published.slice(0, 4)}`}. {span(s)}.
      </p>
      <p className="small">{s.relevance ? `Why it fits: ${s.relevance}` : "Added from a link."}</p>
    </>
  );
}

function Attached({ v, onChange, fail }: { v: AttachedVideo; onChange: () => void; fail: (e: unknown) => void }) {
  const s = v.segment;
  const [playing, setPlaying] = useState("");
  const [checking, setChecking] = useState(false);
  const [offline, setOffline] = useState("");
  const [note, setNote] = useState(v.note);
  const play = async () => {
    setChecking(true);
    setOffline("");
    try {
      const gone = await api.checkVideo(v.record_id, s.video);
      if (gone) onChange();
      else setPlaying(await api.videoPlayer(s.video, s.start, s.end ?? null));
    } catch (e) {
      setOffline(errorText(e));
    }
    setChecking(false);
  };
  return (
    <article className="card video-card">
      {playing ? (
        <iframe
          className="video-frame"
          src={playing}
          title={`${s.title}, ${span(s)}`}
          allow="autoplay; encrypted-media; fullscreen"
          sandbox="allow-scripts allow-same-origin allow-presentation"
        />
      ) : (
        <OutsidePicture service="youtube" id={s.video} label="" />
      )}
      <div>
        <About s={s} />
        {(v.unavailable || offline) && (
          <p className="stale-note" role="status">
            {v.unavailable ?? offline} Your note and this reference stay here.
          </p>
        )}
        <div className="row">
          {!playing && (
            <button className="btn primary" disabled={checking} onClick={play}>
              {checking ? <Loader2 size={13} className="spin" /> : <Play size={13} />} {v.unavailable || offline ? "Check again" : "Play here"}
            </button>
          )}
          <PageLink url={at(s)} fail={fail}>
            Open on YouTube at {clock(s.start * 1000)}
          </PageLink>
          <button className="btn ghost" onClick={() => api.removeVideo(v.record_id).then(onChange, fail)}>
            <Trash2 size={12} /> Remove
          </button>
        </div>
        <label className="video-note small">
          Your note
          <textarea rows={2} value={note} onChange={(e) => setNote(e.target.value)} onBlur={() => note !== v.note && api.noteVideo(v.record_id, note).then(onChange, fail)} />
        </label>
      </div>
    </article>
  );
}

export function LessonVideos({
  bookId,
  chapter,
  concept,
  title,
  finding,
  fail,
}: {
  bookId: string;
  chapter: number;
  concept: number;
  title: string;
  /** The finder is open. */
  finding: boolean;
  fail: (e: unknown) => void;
}) {
  const [mine, setMine] = useState<AttachedVideo[]>([]);
  const [found, setFound] = useState<VideoSegment[] | null>(null);
  const [words, setWords] = useState(title);
  const [link, setLink] = useState("");
  const [key, setKey] = useState("");
  const [hasKey, setHasKey] = useState(false);
  const [busy, setBusy] = useState(false);
  const load = useCallback(() => api.videos(bookId, chapter, concept).then(setMine, fail), [bookId, chapter, concept, fail]);
  useEffect(() => {
    load();
  }, [load]);
  useEffect(() => {
    if (finding) api.hasVideoKey().then(setHasKey, fail);
  }, [finding, fail]);
  const run = async (work: () => Promise<unknown>) => {
    setBusy(true);
    try {
      await work();
    } catch (e) {
      fail(e);
    }
    setBusy(false);
  };
  const answer = (s: VideoSegment, accept: boolean) =>
    run(async () => {
      await api.answerVideo(bookId, chapter, concept, s, accept);
      setFound((f) => f && f.filter((x) => x !== s));
      await load();
    });
  return (
    <>
      {mine.length > 0 && (
        <section className="lesson-videos" aria-label="Videos you added">
          {mine.map((v) => (
            <Attached key={v.record_id} v={v} onChange={load} fail={fail} />
          ))}
        </section>
      )}
      {finding && (
        <section className="card picture-maker" aria-label="Find a video">
          <h3>
            <Film size={16} /> Find a video
          </h3>
          <OutsideGate service="youtube" fail={fail}>
            {hasKey ? (
              <form
                className="paper-search"
                onSubmit={(e) => {
                  e.preventDefault();
                  run(async () => setFound(await api.findVideos(bookId, chapter, concept, words)));
                }}
              >
                <input value={words} onChange={(e) => setWords(e.target.value)} aria-label="Words to search YouTube for" />
                <button className="btn primary" disabled={busy || !words.trim()}>
                  <Search size={13} /> Search YouTube
                </button>
                <button type="button" className="btn ghost" disabled={busy} onClick={() => run(() => api.forgetVideoKey().then(() => setHasKey(false)))}>
                  Remove key
                </button>
              </form>
            ) : (
              <details>
                <summary>Search needs your own YouTube key</summary>
                <p className="small">
                  Make a free YouTube Data API key in Google Cloud and paste it here. It is sent to Google once to
                  check it, then with each search, and is kept in your {KEYCHAIN}. Google allows about 100 searches a
                  day for free.
                </p>
                <form
                  className="paper-search"
                  onSubmit={(e) => {
                    e.preventDefault();
                    run(async () => {
                      await api.saveVideoKey(key);
                      setKey("");
                      setHasKey(true);
                    });
                  }}
                >
                  <input type="password" autoComplete="off" value={key} onChange={(e) => setKey(e.target.value)} aria-label="YouTube Data API key" />
                  <button className="btn" disabled={busy || !key.trim()}>
                    Check and save
                  </button>
                </form>
              </details>
            )}
            <form
              className="paper-search"
              onSubmit={(e) => {
                e.preventDefault();
                run(async () => {
                  const s = await api.videoFromLink(link);
                  setFound((f) => [s, ...(f ?? [])]);
                  setLink("");
                });
              }}
            >
              <input value={link} onChange={(e) => setLink(e.target.value)} aria-label="YouTube link" placeholder="Or paste a YouTube link, with its time" />
              <button className="btn" disabled={busy || !link.trim()}>
                Look it up
              </button>
            </form>
            <div aria-live="polite">
              {busy && (
                <p role="status">
                  <Loader2 size={14} className="spin" /> Asking YouTube
                </p>
              )}
              {found?.length === 0 && !busy && <p className="muted">No video waiting for your answer.</p>}
              {found?.map((s) => (
                <article className="video-card" key={`${s.video}/${s.start}`}>
                  <OutsidePicture service="youtube" id={s.video} label="" />
                  <div>
                    <About s={s} />
                    <div className="row">
                      <button className="btn primary" disabled={busy} onClick={() => answer(s, true)}>
                        <Check size={13} /> Add to lesson
                      </button>
                      <button className="btn" disabled={busy} onClick={() => answer(s, false)}>
                        <X size={13} /> Not this one
                      </button>
                      <PageLink url={at(s)} fail={fail}>
                        Look at it on YouTube
                      </PageLink>
                    </div>
                  </div>
                </article>
              ))}
            </div>
            <p className="muted small">Videos stay on YouTube.{hasKey && " The AI judges them from titles and chapter names, not from watching."}</p>
          </OutsideGate>
        </section>
      )}
    </>
  );
}
