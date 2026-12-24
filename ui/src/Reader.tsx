import * as ToggleGroup from "@radix-ui/react-toggle-group";
import { play } from "./sound";
import {
  ChevronLeft,
  ChevronRight,
  Copy,
  GraduationCap,
  Highlighter,
  StickyNote,
  Trash2,
  X,
  Sparkles,
} from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import {
  Fragment,
  useEffect,
  useRef,
  useState,
  type CSSProperties,
  type ReactNode,
} from "react";
import { ComfortButton } from "./Comfort";
import { ChatPanel, Unit, type ChatSeed } from "./LessonChat";
import {
  api,
  errorText,
  pageWord,
  type ConceptLink,
  type Highlight,
  type Note,
  type Outline,
  type Passage,
} from "./api";

/** Extra text to wrap, under the learner's own highlights (e.g. concept tints). */
export type Tint = {
  key: string;
  text: string;
  wrap: (inner: string) => ReactNode;
};

/** One hue per concept of a chapter, for its chip and its passages. */
const HUES = [205, 150, 280, 30, 330, 95, 250, 0];
const hue = (concept: number) => HUES[concept % HUES.length];

/**
 * Page text with the learner's highlights marked; whitespace-tolerant matching.
 * ponytail: a tint that overlaps a highlight is skipped rather than split.
 */

export function marked(
  stored: string,
  highlights: Highlight[],
  onPick: (h: Highlight, el: HTMLElement) => void,
  tints: Tint[] = [],
): ReactNode {
  const spans: { start: number; end: number; h?: Highlight; t?: Tint }[] = [];
  // Books imported before 0.6 keep PDFium's marks inside words split at a line end.
  const plain = (s: string) => s.replace(/[\u0002\uFFFE]/g, "");
  const text = plain(stored);
  const find = (needle: string) => {
    const pattern = plain(needle)
      .split(/\s+/)
      .map((w) => w.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"))
      .join("\\s+");
    const m = new RegExp(pattern, "i").exec(text);
    return m &&
      !spans.some((s) => m.index < s.end && m.index + m[0].length > s.start)
      ? { start: m.index, end: m.index + m[0].length }
      : null;
  };
  for (const h of highlights) {
    const at = find(h.text);
    if (at) spans.push({ ...at, h });
  }
  for (const t of tints) {
    const at = find(t.text);
    if (at) spans.push({ ...at, t });
  }
  spans.sort((a, b) => a.start - b.start);
  const out: ReactNode[] = [];
  let at = 0;
  for (const s of spans) {
    out.push(<Fragment key={`t${at}`}>{text.slice(at, s.start)}</Fragment>);
    if (s.t) {
      out.push(
        <Fragment key={s.t.key}>
          {s.t.wrap(text.slice(s.start, s.end))}
        </Fragment>,
      );
      at = s.end;
      continue;
    }
    const h = s.h!;
    out.push(
      <mark
        key={h.id}
        className={h.note ? "has-note" : ""}
        tabIndex={0}
        onClick={(e) => onPick(h, e.currentTarget)}
        onKeyDown={(e) => e.key === "Enter" && onPick(h, e.currentTarget)}
      >
        {text.slice(s.start, s.end)}
      </mark>,
    );
    at = s.end;
  }
  out.push(<Fragment key="end">{text.slice(at)}</Fragment>);
  return out;
}

/**
 * Manual reading. With a concept: only the pages its lesson was written from.
 * Without: the whole book, opened at `chapter`. PDFs show the printed page;
 * EPUBs have no fixed pages, so they show the text of each section.
 */
export function Reader({
  bookId,
  chapter,
  concept,
  at: start,
  find,
  onFullBook,
  onLesson,
  onStartLesson,
  fail,
}: {
  bookId: string;
  chapter: number;
  concept: number | null;
  /** Page to open at; defaults to the start of the chapter or concept. */
  at?: number;
  /** Text to mark on the page at `at` (a search result); opens the Text view. */
  find?: string;
  onFullBook: (chapter: number, page: number) => void;
  /** Open the lesson for a concept this page teaches. */
  onLesson: (chapter: number, concept: number) => void;
  /** "Read first": start the after-reading lesson for this concept. */
  onStartLesson?: () => void;
  fail: (e: unknown) => void;
}) {
  const [links, setLinks] = useState<ConceptLink[]>([]);
  const [highlights, setHighlights] = useState<Highlight[]>([]);
  const [notebook, setNotebook] = useState<Note[]>([]);
  const [showList, setShowList] = useState(false);
  // The side chat, held to the chapter it was opened in while pages turn.
  const [chat, setChat] = useState<{ chapter: number; seed: ChatSeed } | null>(null);
  // Floating "Highlight" button over a text selection.
  const [selection, setSelection] = useState<{
    text: string;
    x: number;
    y: number;
  } | null>(null);
  // The highlight whose note is open.
  const [open, setOpen] = useState<{
    h: Highlight;
    x: number;
    y: number;
  } | null>(null);
  const [note, setNote] = useState("");
  // Text on this page that belongs to each concept, and the concept in focus.
  const [passages, setPassages] = useState<Passage[]>([]);
  const [hot, setHot] = useState<string | null>(null);

  useEffect(() => {
    api.pageConcepts(bookId).then(setLinks, () => {});
    api.notebook().then(setNotebook, () => {});
    const refresh = () => api.highlights(bookId).then(
      (all) => setHighlights(all.filter((h) => !h.lesson)),
      () => {},
    );
    void refresh();
    window.addEventListener("note-synced", refresh);
    return () => window.removeEventListener("note-synced", refresh);
  }, [bookId]);
  const [outline, setOutline] = useState<Outline | null>(null);
  const [title, setTitle] = useState<string | null>(null);
  const [span, setSpan] = useState<{ start: number; end: number } | null>(null);
  const [page, setPage] = useState(1);
  const [texts, setTexts] = useState<Map<number, string>>(new Map());
  const [printed, setPrinted] = useState(!find);
  const [image, setImage] = useState<{ page: number; url: string } | null>(
    null,
  );
  const [imageProblem, setImageProblem] = useState<string | null>(null);
  const images = useRef(new Map<number, Promise<string>>());

  useEffect(() => {
    let live = true;
    (async () => {
      const o = await api.outline(bookId);
      const total = Math.max(1, ...o.chapters.map((c) => c.end_page));
      let s = { start: 1, end: total };
      let at = (o.chapters[chapter]?.start_page ?? 0) + 1;
      if (concept !== null) {
        s = await api.conceptPages(bookId, chapter, concept);
        at = s.start;
        const plan = await api.chapterPlan(bookId, chapter);
        if (live) setTitle(plan.concepts[concept]?.title ?? null);
      }
      const pages = await api.readPages(bookId, s.start, s.end);
      if (!live) return;
      setOutline(o);
      setSpan(s);
      setPage(start && start >= s.start && start <= s.end ? start : at);
      setPrinted(o.format === "pdf" && !find);
      setTexts(new Map(pages.map((p) => [p.page, p.text])));
    })().catch(fail);
    return () => {
      live = false;
    };
  }, [bookId, chapter, concept, start, fail]);

  // The app keeps the last pages; this only joins two requests for one page.
  const render = (n: number) => {
    let hit = images.current.get(n);
    if (!hit) {
      hit = api.pageImage(bookId, n);
      images.current.set(n, hit);
      const done = () => images.current.delete(n);
      hit.then(done, done);
    }
    return hit;
  };

  // Show the printed page, and get the next one ready.
  useEffect(() => {
    if (!span || !printed) return;
    let live = true;
    setImageProblem(null);
    render(page).then(
      (url) => live && setImage({ page, url }),
      (e) => live && setImageProblem(errorText(e)),
    );
    if (page < span.end) render(page + 1).catch(() => {});
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [page, printed, span]);

  // Which way the last page turn went, for the slide direction.
  const turn = useRef(1);
  const go = (step: (p: number) => number) => {
    setSelection(null);
    setOpen(null);
    if (span)
      setPage((p) => {
        const next = Math.min(span.end, Math.max(span.start, step(p)));
        turn.current = next >= p ? 1 : -1;
        return next;
      });
  };

  const select = () => {
    const sel = window.getSelection();
    const text = sel?.toString().trim() ?? "";
    if (!sel || sel.rangeCount === 0 || text.length < 3)
      return setSelection(null);
    const r = sel.getRangeAt(0).getBoundingClientRect();
    setSelection({ text, x: r.left + r.width / 2, y: r.top });
  };
  const highlight = async (withNote = false) => {
    if (!selection) return;
    try {
      const h = await api.addHighlight(bookId, page, selection.text);
      setHighlights((all) => [...all, h]);
      play("saved");
      window.getSelection()?.removeAllRanges();
      if (withNote) {
        setNote("");
        setOpen({ h, x: selection.x, y: selection.y + 24 });
      }
    } catch (e) {
      fail(e);
    }
    setSelection(null);
  };
  useEffect(() => {
    let live = true;
    setPassages([]);
    api.pagePassages(bookId, page).then(
      (p) => live && setPassages(p),
      () => {},
    );
    return () => {
      live = false;
    };
  }, [bookId, page]);
  const pick = (h: Highlight, el: HTMLElement) => {
    const r = el.getBoundingClientRect();
    setNote(h.note);
    setOpen({ h, x: r.left + r.width / 2, y: r.bottom });
  };
  const saveNote = async () => {
    if (!open) return;
    if (note.trim() !== open.h.note)
      setHighlights(
        await api
          .setHighlightNote(bookId, open.h.id, note, open.h.note)
          .catch((e) => (fail(e), highlights)),
      );
    setOpen(null);
  };
  const remove = async () => {
    if (!open) return;
    setHighlights(
      await api
        .deleteHighlight(bookId, open.h.id, open.h.note)
        .catch((e) => (fail(e), highlights)),
    );
    setOpen(null);
  };

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (
        e.target instanceof HTMLInputElement ||
        e.target instanceof HTMLTextAreaElement
      )
        return;
      if (e.key === "ArrowRight" || e.key === "PageDown") go((p) => p + 1);
      if (e.key === "ArrowLeft" || e.key === "PageUp") go((p) => p - 1);
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  });

  if (!outline || !span)
    return <div className="reader-loading">Opening the book…</div>;
  const word = pageWord(outline.format);
  const words = pageWord(outline.format, true);
  const chapterAt = outline.chapters.findIndex(
    (c) => page > c.start_page && page <= c.end_page,
  );
  const chapterHere = outline.chapters[chapterAt];
  const explain = () => {
    if (!selection) return;
    setShowList(false);
    setChat({ chapter: chapterAt, seed: { text: "What does this passage mean?", send: true, phrase: selection.text } });
    window.getSelection()?.removeAllRanges();
    setSelection(null);
  };
  const text = texts.get(page);
  const here = links.filter((l) => page >= l.start && page <= l.end);
  const onPage = highlights.filter((h) => h.page === page);
  const pageNotes = notebook.filter((n) => n.sources.some((s) => s.book_id === bookId && s.page === page));
  const found: Tint[] =
    find && page === start
      ? [{ key: "found", text: find, wrap: (inner) => <mark className="found" ref={(el) => el?.scrollIntoView({ block: "center" })}>{inner}</mark> }]
      : [];
  const tints: Tint[] = [...found, ...passages.map((p, i): Tint => {
    const key = `${p.chapter}/${p.concept}`;
    return {
      key: `p${i}`,
      text: p.text,
      wrap: (inner) => (
        <span
          className={`tint ${hot === key ? "hot" : ""} ${hot && hot !== key ? "dim" : ""}`}
          style={{ "--hue": hue(p.concept) } as CSSProperties}
          title={`${p.title}${p.quoted ? " · quoted in the lesson" : ""}`}
          onMouseEnter={() => setHot(key)}
          onMouseLeave={() => setHot(null)}
        >
          {inner}
        </span>
      ),
    };
  })];

  return (
    <div className="reader">
      <div className="reader-bar">
        <div className="reader-title">
          <span className="eyebrow">
            {concept !== null
              ? `Reading the source · ${words} ${span.start}–${span.end}`
              : "The whole book"}
          </span>
          <h2>
            {concept !== null ? (title ?? "This concept") : outline.title}
          </h2>
        </div>
        <div className="reader-tools">
          {!printed && <ComfortButton />}
          {outline.format === "pdf" && (
            <ToggleGroup.Root
              className="seg"
              type="single"
              aria-label="View"
              value={printed ? "printed" : "text"}
              onValueChange={(v) => v && setPrinted(v === "printed")}
            >
              <ToggleGroup.Item value="printed">
                Printed {word}
              </ToggleGroup.Item>
              <ToggleGroup.Item value="text">Text</ToggleGroup.Item>
            </ToggleGroup.Root>
          )}
          <button
            className={`btn ghost ${showList ? "on" : ""}`}
            onClick={() => (setChat(null), setShowList(!showList))}
            aria-expanded={showList}
          >
            <Highlighter size={14} /> Highlights
            {highlights.length ? ` (${highlights.length})` : ""}
          </button>
          {concept !== null && (
            <button
              className="btn ghost"
              onClick={() => onFullBook(chapterHere?.index ?? chapter, page)}
            >
              Open the whole book
            </button>
          )}
          {onStartLesson && (
            <button className="btn primary" onClick={onStartLesson}>
              <GraduationCap size={14} /> Done reading: start the lesson
            </button>
          )}
        </div>
      </div>

      {here.length > 0 && (
        <div
          className="page-links"
          aria-label={`Concepts taught from this ${word}`}
        >
          <span className="muted">This {word} teaches</span>
          {here.map((l) => (
            <button
              key={`${l.chapter}/${l.concept}`}
              className={`chip ${hot === `${l.chapter}/${l.concept}` ? "hot" : ""}`}
              style={{ "--hue": hue(l.concept) } as CSSProperties}
              onClick={() => onLesson(l.chapter, l.concept)}
              onMouseEnter={() => setHot(`${l.chapter}/${l.concept}`)}
              onMouseLeave={() => setHot(null)}
              onFocus={() => setHot(`${l.chapter}/${l.concept}`)}
              onBlur={() => setHot(null)}
            >
              <span className="dot" aria-hidden /> {l.title}{" "}
              <ChevronRight size={12} />
            </button>
          ))}
        </div>
      )}

      <div className={`reader-body ${showList || chat ? "with-list" : ""}`}>
        <div
          className="reader-page"
          onScroll={() => (setSelection(null), setOpen(null))}
        >
          <motion.div
            key={`${page}/${printed}`}
            className="page-turn"
            initial={{ opacity: 0, x: turn.current * 28 }}
            animate={{ opacity: 1, x: 0 }}
            transition={{ duration: 0.22, ease: [0.22, 1, 0.36, 1] }}
          >
            {printed ? (
              imageProblem ? (
                <p className="problem">{imageProblem}</p>
              ) : image?.page === page ? (
                <img src={image.url} alt={`${word} ${page}`} />
              ) : (
                <div className="reader-loading">
                  Rendering {word} {page}…
                </div>
              )
            ) : (
              <article
                className="reader-text"
                onMouseUp={select}
                onKeyUp={select}
              >
                {text?.trim() ? (
                  marked(text, onPage, pick, tints)
                ) : (
                  <p className="muted">
                    {outline.text_gone
                      ? "The book's text isn't here. Add the same book file to your library to read it."
                      : `No text on this ${word}.`}
                  </p>
                )}
              </article>
            )}
          </motion.div>
          {printed && (
            <p className="reader-hint muted">
              Switch to Text to highlight passages.
            </p>
          )}
        </div>
        {showList && (
          <aside className="hl-list" aria-label="Highlights in this book">
            <div className="source-head">
              <h3>Highlights</h3>
              <button
                className="btn ghost icon-btn"
                aria-label="Close highlights"
                onClick={() => setShowList(false)}
              >
                <X size={15} />
              </button>
            </div>
            <div className="hl-list-body">
              {highlights.length === 0 && (
                <p className="muted">
                  Select text in the Text view and choose Highlight. Your
                  passages and notes collect here.
                </p>
              )}
              {pageNotes.length > 0 && (
                <>
                  <h4>Notebook notes on this {word}</h4>
                  {pageNotes.map((n) => (
                    <p key={n.id} className="hl-row">
                      <strong>{n.title || "Untitled"}</strong>
                      <span className="hl-note">{n.body.length > 280 ? `${n.body.slice(0, 280)}…` : n.body}</span>
                    </p>
                  ))}
                </>
              )}
              {[...highlights]
                .sort((a, b) => a.page - b.page)
                .map((h) => (
                  <button
                    key={h.id}
                    className="hl-row"
                    disabled={h.page < span.start || h.page > span.end}
                    onClick={() => (setPrinted(false), go(() => h.page))}
                  >
                    <span className="muted">
                      {word[0].toUpperCase() + word.slice(1)} {h.page}
                    </span>
                    <mark>
                      {h.text.length > 140
                        ? `${h.text.slice(0, 140)}…`
                        : h.text}
                    </mark>
                    {h.note && <span className="hl-note">{h.note}</span>}
                  </button>
                ))}
            </div>
          </aside>
        )}
        {chat && (
          <Unit.Provider value={word}>
            <ChatPanel
              key={chat.chapter}
              bookId={bookId}
              chapter={chat.chapter}
              concept={null}
              seed={chat.seed}
              onSource={(p) => {
                if (p == null) return;
                // A concept's reading holds only its pages; the whole book has the rest.
                if (p < span.start || p > span.end) return onFullBook(chat.chapter, p);
                setPrinted(false);
                go(() => p);
              }}
              onClose={() => setChat(null)}
            />
          </Unit.Provider>
        )}
      </div>

      <AnimatePresence>
        {selection && (
          <div
            className="sel-anchor"
            style={{ left: selection.x, top: selection.y }}
          >
            <motion.div
              className="sel-menu glass"
              initial={{ opacity: 0, y: 6, scale: 0.96, filter: "blur(4px)" }}
              animate={{
                opacity: 1,
                y: 0,
                scale: 1,
                filter: "blur(0px)",
                transition: { duration: 0.26, ease: [0.22, 1, 0.36, 1] },
              }}
              exit={{
                opacity: 0,
                y: 4,
                scale: 0.98,
                filter: "blur(2px)",
                transition: { duration: 0.16, ease: [0.4, 0, 1, 1] },
              }}
              onMouseDown={(e) => e.preventDefault()}
              role="menu"
            >
              {chapterHere && (
                <button role="menuitem" onClick={explain}>
                  <Sparkles size={13} /> Explain
                </button>
              )}
              <button role="menuitem" onClick={() => highlight()}>
                <Highlighter size={13} /> Highlight
              </button>
              <button role="menuitem" onClick={() => highlight(true)}>
                <StickyNote size={13} /> Add note
              </button>
              <button
                role="menuitem"
                onClick={() => (
                  navigator.clipboard.writeText(selection.text).catch(() => {}),
                  setSelection(null)
                )}
              >
                <Copy size={13} /> Copy
              </button>
            </motion.div>
          </div>
        )}
      </AnimatePresence>
      {open && (
        <div
          className="hl-pop glass"
          style={{ left: open.x, top: open.y }}
          role="dialog"
          aria-label="Highlight note"
        >
          <textarea
            autoFocus
            value={note}
            rows={3}
            maxLength={5000}
            aria-label="Note"
            placeholder="Add a note…"
            onChange={(e) => setNote(e.target.value)}
            onKeyDown={(e) => e.key === "Escape" && setOpen(null)}
          />
          <div className="row">
            <button
              className="btn ghost"
              onClick={remove}
              aria-label="Delete highlight"
            >
              <Trash2 size={13} /> Delete
            </button>
            <button className="btn primary" onClick={saveNote}>
              Save
            </button>
          </div>
        </div>
      )}

      <div className="reader-nav">
        <button
          className="btn"
          disabled={page <= span.start}
          onClick={() => go((p) => p - 1)}
          aria-label="Previous"
        >
          <ChevronLeft size={16} />
        </button>
        <label>
          {word[0].toUpperCase() + word.slice(1)}{" "}
          <input
            type="number"
            min={span.start}
            max={span.end}
            value={page}
            onChange={(e) => go(() => Number(e.target.value) || page)}
          />{" "}
          of {span.start === 1 ? span.end : `${span.start}–${span.end}`}
        </label>
        <button
          className="btn"
          disabled={page >= span.end}
          onClick={() => go((p) => p + 1)}
          aria-label="Next"
        >
          <ChevronRight size={16} />
        </button>
        {chapterHere && (
          <span className="reader-chapter">{chapterHere.title}</span>
        )}
      </div>
    </div>
  );
}
