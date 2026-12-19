// D03 illustrations: the AI proposes a scene, the learner edits it and sees the
// exact prompt, where it goes and what it costs. Only Draw sends it.
import { Brush, ImagePlus, Loader2, RefreshCw, Trash2 } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { api, type Illustration as Picture, type IllustrationQuote, type Scene } from "./api";
import { coverColor } from "./App";
import { MangaImage } from "./Comic";

const ENGINE: Record<Picture["engine"], string> = { openai: "OpenAI", codex: "Codex" };
const usd = (n: number) => `$${n.toFixed(n < 0.1 ? 3 : 2)}`;

/** Who drew a picture, when, and what it cost. */
const credit = (p: Picture) =>
  `Drawn by ${ENGINE[p.engine]}${p.engine === "openai" ? ` (${p.model}, ${p.quality} quality)` : ""} on ${new Date(p.at).toLocaleDateString()}${
    p.cost_microusd != null ? `, cost ${usd(p.cost_microusd / 1e6)}` : p.engine === "codex" ? ", with a ChatGPT plan" : ""
  }.`;

export function LessonPicture({
  bookId,
  chapter,
  concept,
  readFirst,
  making,
  onDone,
  fail,
}: {
  bookId: string;
  chapter: number;
  concept: number;
  readFirst: boolean;
  /** The maker is open. */
  making: boolean;
  onDone: () => void;
  fail: (e: unknown) => void;
}) {
  const [all, setAll] = useState<Picture[]>([]);
  const [scene, setScene] = useState<Scene | null>(null);
  const [quote, setQuote] = useState<IllustrationQuote | null>(null);
  const [busy, setBusy] = useState<"scene" | "draw" | null>(null);
  const [color, setColor] = useState("");
  const live = useRef(true);
  useEffect(() => {
    live.current = true;
    api.illustrations(bookId, chapter, concept).then((p) => live.current && setAll(p), fail);
    coverColor(bookId).then((c) => {
      if (live.current && c) setColor(`#${c.pal.bg.map((v) => Math.round(v).toString(16).padStart(2, "0")).join("")}`);
    }, () => {});
    return () => void (live.current = false);
  }, [bookId, chapter, concept, fail]);

  const propose = useCallback(() => {
    setBusy("scene");
    api
      .planIllustration(bookId, chapter, concept, readFirst)
      .then((s) => live.current && setScene(s), fail)
      .finally(() => live.current && setBusy(null));
  }, [bookId, chapter, concept, readFirst, fail]);
  useEffect(() => {
    if (making && !scene && !busy) propose();
    // Once per opening: a failure waits for the learner to press the button.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [making]);

  // Settings can change where a picture goes and what it costs.
  const [settings, setSettings] = useState(0);
  useEffect(() => {
    const closed = () => setSettings((n) => n + 1);
    window.addEventListener("settings-closed", closed);
    return () => window.removeEventListener("settings-closed", closed);
  }, []);
  // The preview follows the words being edited.
  const text = scene?.scene ?? "";
  useEffect(() => {
    setQuote(null);
    if (!making || !text.trim()) return;
    let now = true;
    const t = setTimeout(
      () => api.illustrationQuote(bookId, chapter, concept, text, color).then((q) => now && setQuote(q), () => {}),
      250,
    );
    return () => {
      now = false;
      clearTimeout(t);
    };
  }, [making, text, color, bookId, chapter, concept, busy, settings]);

  const draw = () => {
    if (!scene || !quote) return;
    setBusy("draw");
    api
      .drawIllustration(bookId, chapter, concept, scene, color, quote)
      .then((p) => {
        if (!live.current) return;
        setAll((old) => [p, ...old.filter((x) => x.id !== p.id)]);
        onDone();
      }, fail)
      .finally(() => live.current && setBusy(null));
  };
  const remove = (p: Picture) => api.deleteIllustration(p.id).then(() => setAll((old) => old.filter((x) => x.id !== p.id)), fail);
  const shown = all[0];
  return (
    <>
      {shown && (
        <figure className="lesson-picture">
          <MangaImage digest={shown.digest} label={shown.scene.alt} />
          <figcaption>
            <span>{shown.scene.alt}</span>
            <span className="muted small">
              An AI illustration, not from the book. {credit(shown)}
              <button className="btn ghost" onClick={() => remove(shown)} aria-label={all.length > 1 ? "Delete this picture and show the one before" : "Delete this picture"}>
                <Trash2 size={12} /> Delete
              </button>
            </span>
          </figcaption>
        </figure>
      )}
      {making && (
        <section className="card picture-maker" aria-label="Make a picture of this idea">
          <h3>Picture this idea</h3>
          {busy === "scene" ? (
            <p role="status">
              <Loader2 size={14} className="spin" /> Choosing a scene
            </p>
          ) : !scene ? (
            <button className="btn" onClick={propose}>
              <ImagePlus size={13} /> Suggest a scene
            </button>
          ) : (
            <>
              <label>
                Scene
                <textarea rows={5} value={scene.scene} disabled={busy !== null} onChange={(e) => setScene({ ...scene, scene: e.target.value })} />
              </label>
              <label>
                Description for screen readers
                <input value={scene.alt} disabled={busy !== null} onChange={(e) => setScene({ ...scene, alt: e.target.value })} />
              </label>
              {quote && (
                <div className="picture-quote">
                  <p>
                    <strong>{quote.saved ? "Already drawn." : `Goes to ${ENGINE[quote.engine]}.`}</strong>{" "}
                    {quote.saved
                      ? "The saved picture is shown again at no cost."
                      : quote.engine === "codex"
                        ? "Counts against your ChatGPT plan's image allowance. Nothing is billed here."
                        : `About ${usd(quote.estimate_usd ?? 0)} at ${quote.quality} quality, with ${usd(quote.left_usd ?? 0)} left of your image budget.`}
                  </p>
                  <details>
                    <summary>Exactly what is sent</summary>
                    <p className="picture-prompt">{quote.prompt}</p>
                    <p className="muted small">
                      {quote.engine === "codex" && "With it goes one fixed line that asks Codex to draw this, in a landscape shape. "}
                      Nothing else: no chapter text, quotes, book title or name.
                    </p>
                  </details>
                  {quote.blocked && (
                    <p className="stale-note" role="alert">
                      {quote.blocked} Nothing was sent.
                    </p>
                  )}
                </div>
              )}
              <div className="row">
                <button className="btn primary" disabled={busy !== null || !quote || !!quote.blocked} onClick={draw}>
                  {busy === "draw" ? <Loader2 size={13} className="spin" /> : <Brush size={13} />} {busy === "draw" ? "Drawing, about a minute" : quote?.saved ? "Show it" : "Draw"}
                </button>
                <button className="btn ghost" disabled={busy !== null} onClick={propose}>
                  <RefreshCw size={13} /> Another scene
                </button>
                {quote?.blocked && (
                  <button className="btn ghost" onClick={() => fail(quote.blocked)}>
                    Open Settings
                  </button>
                )}
              </div>
            </>
          )}
        </section>
      )}
    </>
  );
}
