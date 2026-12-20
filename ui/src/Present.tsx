import * as Dialog from "@radix-ui/react-dialog";
import { ChevronLeft, ChevronRight, Languages, Loader2, Play, Square, X } from "lucide-react";
import { useEffect, useMemo, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import type { Block, Lesson, Translation } from "./api";
import { useFocusBack } from "./Comfort";
import { move, sameSpot, slidesFor, type At, type Depth } from "./slides";
import { say, voicePrefs } from "./voice";

/*
 * V06: present a lesson one part per slide, and translate one part.
 */

/** What the reader hears for the step on screen: a new paragraph alone, or the whole slide. */
function spoken(block: Block | null, step: number, el: HTMLElement | null): string {
  if (block?.type === "explain" && step > 0) return block.paragraphs[step] ?? "";
  return el?.innerText ?? "";
}

export function PresentView({ lesson, render, onClose }: { lesson: Lesson; render: (block: Block) => ReactNode; onClose: () => void }) {
  const focusBack = useFocusBack();
  const [depth, setDepth] = useState<Depth>(() => (localStorage.getItem("presentDepth") === "overview" ? "overview" : "full"));
  const slides = useMemo(() => slidesFor(lesson.blocks, depth), [lesson.blocks, depth]);
  const [at, setAt] = useState<At>({ slide: 0, step: 0 });
  const [playing, setPlaying] = useState(false);
  const body = useRef<HTMLDivElement>(null);
  const lastSlide = slides.length - 1;
  // The lesson can change under an open presentation (a hide or rewrite finishing): stay in range.
  const here: At =
    at.slide > lastSlide ? { slide: lastSlide, step: 0 } : { slide: at.slide, step: Math.min(at.step, slides[at.slide].steps - 1) };
  const slide = slides[here.slide];
  const block = slide.index >= 0 ? lesson.blocks[slide.index] : null;
  const shown: Block | null =
    block?.type === "explain" ? { ...block, paragraphs: block.paragraphs.slice(0, depth === "overview" ? 1 : here.step + 1) } : block;
  const atEnd = here.slide === lastSlide && here.step === slides[lastSlide].steps - 1;
  const go = (dir: 1 | -1) => setAt(move(slides, here, dir));
  const pickDepth = (d: Depth) => {
    setAt(sameSpot(slides, slidesFor(lesson.blocks, d), here));
    setDepth(d);
    localStorage.setItem("presentDepth", d);
  };
  const canSpeak = "speechSynthesis" in window && voicePrefs().listen;

  // Read aloud what is on screen; while playing, move on when it ends.
  useEffect(() => {
    if (!playing) return;
    let stopped = false;
    const done = (error?: unknown) => {
      if (stopped) return;
      const next = move(slides, here, 1);
      if (error || (next.slide === here.slide && next.step === here.step)) setPlaying(false);
      else setAt(next);
    };
    const text = spoken(block, here.step, body.current).trim();
    // Nothing to say (a figure with no words): give it a moment on screen instead.
    const wait = text ? null : setTimeout(() => done(), 3000);
    const halt = text ? say([text], () => {}, done) : () => {};
    return () => {
      stopped = true;
      if (wait) clearTimeout(wait);
      halt();
    };
    // `block` and `here` follow from `at` and `slides`.
  }, [playing, at, slides]);

  const onKey = (e: KeyboardEvent) => {
    if (e.defaultPrevented || e.altKey || e.ctrlKey || e.metaKey) return;
    const t = e.target as HTMLElement;
    if (/^(INPUT|TEXTAREA|SELECT)$/.test(t.tagName)) return;
    if (e.key === "ArrowRight") go(1);
    else if (e.key === "ArrowLeft") go(-1);
    else if (e.key === "Home") setAt({ slide: 0, step: 0 });
    else if (e.key === "End") setAt({ slide: lastSlide, step: slides[lastSlide].steps - 1 });
    else return;
    e.preventDefault();
  };

  return (
    <Dialog.Root open onOpenChange={(open) => !open && onClose()}>
      {/* Inside the app element, so the book's colors apply. */}
      <Dialog.Portal container={document.querySelector<HTMLElement>(".app") ?? undefined}>
        {/* It fills the window: only a message can be "outside", and closing that must not close this. */}
        <Dialog.Content onCloseAutoFocus={focusBack} onInteractOutside={(e) => e.preventDefault()} className="present" aria-describedby={undefined} onKeyDown={onKey}>
          <div className="present-bar">
            <Dialog.Title className="present-title">{lesson.concept}</Dialog.Title>
            <div className="present-depth" role="group" aria-label="Depth">
              {(["overview", "full"] as Depth[]).map((d) => (
                <button key={d} className={`chip ${depth === d ? "on" : ""}`} aria-pressed={depth === d} onClick={() => pickDepth(d)}>
                  {d === "overview" ? "Overview" : "Full"}
                </button>
              ))}
            </div>
            {canSpeak && (
              <button className="btn ghost" aria-pressed={playing} onClick={() => setPlaying((p) => !p)}>
                {playing ? <Square size={13} /> : <Play size={13} />} {playing ? "Stop reading" : "Read aloud"}
              </button>
            )}
            <Dialog.Close className="btn ghost icon-btn" aria-label="Leave the presentation">
              <X size={15} />
            </Dialog.Close>
          </div>
          <div className="present-progress" aria-hidden>
            <span style={{ width: `${((here.slide + 1) / slides.length) * 100}%` }} />
          </div>
          <div className="present-slide" ref={body} key={here.slide} tabIndex={0} role="region" aria-label="Slide">
            {shown ? (
              render(shown)
            ) : (
              <div className="present-cover">
                <h2>{lesson.concept}</h2>
                <p>{lesson.hook}</p>
              </div>
            )}
          </div>
          <div className="present-nav">
            <button className="btn ghost" disabled={here.slide === 0 && here.step === 0} onClick={() => go(-1)}>
              <ChevronLeft size={14} /> Back
            </button>
            <span role="status">
              Slide {here.slide + 1} of {slides.length}
              {slide.steps > 1 ? `, paragraph ${here.step + 1} of ${slide.steps}` : ""}
            </span>
            <button className="btn primary" disabled={atEnd} onClick={() => go(1)}>
              {here.step + 1 < slide.steps ? "Show more" : "Next"} <ChevronRight size={14} />
            </button>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

/** Must match `LANGUAGES` in crates/teaching/src/translate.rs. */
export const LANGUAGES: [string, string][] = [
  ["en", "English"],
  ["es", "Spanish"],
  ["fr", "French"],
  ["de", "German"],
  ["it", "Italian"],
  ["pt", "Portuguese"],
  ["ru", "Russian"],
  ["uk", "Ukrainian"],
  ["zh", "Chinese"],
  ["ja", "Japanese"],
  ["ko", "Korean"],
  ["ar", "Arabic"],
];

/** Must match `TRANSLATABLE` in crates/teaching/src/translate.rs: prose parts, not quotes or formulas. */
export const TRANSLATABLE = ["explain", "key_idea", "analogy", "steps", "compare", "timeline", "quiz", "flashcards", "scenario", "counterpoint", "diagram"];

/** Below a part: pick a language, translate, and show the translation, alone or next to the original. */
export function TranslatePart({
  id,
  original,
  load,
  translate,
  render,
  onClose,
}: {
  id: string;
  original: Block;
  load: (language: string) => Promise<Translation | null>;
  translate: (language: string) => Promise<Translation>;
  render: (block: Block) => ReactNode;
  onClose: () => void;
}) {
  const [lang, setLang] = useState(() => localStorage.getItem("translateTo") ?? "es");
  const [done, setDone] = useState<Translation | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [side, setSide] = useState(false);
  const live = useRef(lang);
  useEffect(() => {
    live.current = lang;
    setDone(null);
    setError("");
    load(lang).then((t) => live.current === lang && setDone(t), () => {});
    // `load` is a new function each render; the language decides.
  }, [lang]);
  const pick = (code: string) => {
    setLang(code);
    localStorage.setItem("translateTo", code);
  };
  const go = () => {
    const asked = lang;
    setBusy(true);
    setError("");
    translate(asked)
      .then((t) => live.current === asked && setDone(t), (e) => live.current === asked && setError(String(e)))
      .finally(() => setBusy(false));
  };
  const name = LANGUAGES.find(([c]) => c === lang)?.[1] ?? lang;
  return (
    <div className="translate-form" id={id} role="region" aria-label="Translate this part">
      <div className="row">
        <label className="kicker" htmlFor={`${id}-lang`}>
          Translate into
        </label>
        <select id={`${id}-lang`} value={lang} onChange={(e) => pick(e.target.value)} disabled={busy}>
          {LANGUAGES.map(([code, label]) => (
            <option key={code} value={code}>
              {label}
            </option>
          ))}
        </select>
        {!done && (
          <button className="btn primary" disabled={busy} onClick={go}>
            {busy ? <Loader2 size={12} className="spin" /> : <Languages size={12} />} {busy ? "Translating…" : "Translate"}
          </button>
        )}
        {done && (
          <label className="row">
            <input type="checkbox" checked={side} onChange={(e) => setSide(e.target.checked)} /> Side by side
          </label>
        )}
        <button className="btn ghost" onClick={onClose}>
          Close
        </button>
      </div>
      {error && <p role="alert">{error}</p>}
      {done && (
        <>
          <p className="translation-label" role="status">
            <Languages size={12} aria-hidden /> Translated by AI into {done.name || name}. Book passages stay in the book's language.
          </p>
          <div className={side ? "translation-pair" : ""}>
            {side && <div className="translation-original">{render(original)}</div>}
            <div className="translation" lang={done.language}>
              {render(done.block)}
            </div>
          </div>
        </>
      )}
    </div>
  );
}
