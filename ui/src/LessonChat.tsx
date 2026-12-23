// The lesson's chat, source drawer, source badges and microphone button.
import { createContext, useContext, useEffect, useRef, useState, type ReactNode } from "react";
import {
  ArrowRight,
  BookOpen,
  Check,
  CornerDownRight,
  Loader2,
  Mic,
  PanelRightClose,
  Plus,
  Sparkles,
  Square,
  TriangleAlert,
} from "lucide-react";
import { api, errorText, type Evidence, type QaRecord, type SourcePage } from "./api";
import { marked } from "./Reader";
import { Tip } from "./Tip";
import { record, voicePrefs } from "./voice";

/** "page" or "section" for the current book, for every page link. */
export const Unit = createContext("page");
export const Cap = (w: string) => w[0].toUpperCase() + w.slice(1);

/** A question for the chat; `send` asks it right away. */
export type ChatSeed = {
  text: string;
  send?: boolean;
  phrase?: string;
  after?: number;
};

/** Side chat: questions about this concept or chapter, answered only from the chapter. */
export function ChatPanel({
  bookId,
  chapter,
  concept,
  seed,
  onAmend,
  onSource,
  onClose,
}: {
  bookId: string;
  chapter: number;
  /** Null in the reader, where questions are about the chapter. */
  concept: number | null;
  seed: ChatSeed | null;
  /** Add an answer to the lesson; `after` null means at the end. Absent outside lessons. */
  onAmend?: (
    question: string,
    phrase: string | null,
    after: number | null,
  ) => Promise<void>;
  onSource: (page?: number | null, find?: string) => void;
  onClose: () => void;
}) {
  const unit = useContext(Unit);
  const [history, setHistory] = useState<QaRecord[]>([]);
  const [question, setQuestion] = useState("");
  // The answer the next question follows up on, and the passage it's about.
  const [replyTo, setReplyTo] = useState<QaRecord | null>(null);
  const [anchor, setAnchor] = useState<string | null>(null);
  const [asking, setAsking] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  // Where an "I don't get it" question came from, and answers already added.
  const [origin, setOrigin] = useState<
    Record<string, { phrase: string; after: number }>
  >({});
  const [added, setAdded] = useState<Set<string>>(new Set());
  const [adding, setAdding] = useState<string | null>(null);
  const add = (q: string) => {
    setAdding(q);
    onAmend?.(q, origin[q]?.phrase ?? null, origin[q]?.after ?? null)
      ?.then(
        () => setAdded((s) => new Set(s).add(q)),
        (e) => setProblem(errorText(e)),
      )
      .finally(() => setAdding(null));
  };
  const body = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLTextAreaElement>(null);

  useEffect(() => {
    setHistory([]);
    api.questions(bookId, chapter, concept).then(setHistory, () => {});
  }, [bookId, chapter, concept]);
  useEffect(() => input.current?.focus(), []);
  // Each seed is used once. One that arrives while an answer is on the way waits.
  const used = useRef<ChatSeed | null>(null);
  useEffect(() => {
    if (!seed || used.current === seed || (seed.send && asking)) return;
    used.current = seed;
    if (seed.send) {
      if (seed.phrase !== undefined)
        setOrigin((o) => ({
          ...o,
          [seed.text]: { phrase: seed.phrase!, after: seed.after ?? 0 },
        }));
      ask(seed.text, seed.phrase ?? null);
    } else {
      setQuestion(seed.text);
      input.current?.focus();
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [seed, asking]);
  // Keep the newest message in view.
  useEffect(() => {
    body.current?.scrollTo({
      top: body.current.scrollHeight,
      behavior: "smooth",
    });
  }, [history, asking]);

  const ask = async (text?: string, about: string | null = anchor) => {
    const q = (text ?? question).trim();
    if (!q || asking) return;
    setAsking(q);
    setProblem(null);
    if (text === undefined) setQuestion("");
    try {
      const qa = await api.ask(bookId, chapter, concept, q, text === undefined ? (replyTo?.id ?? null) : null, about);
      setHistory((h) => [...h, qa]);
      setReplyTo(null);
      setAnchor(null);
    } catch (e) {
      setProblem(errorText(e));
      // Give the question back so it can be retried, with its passage.
      // A newer draft stays as it is.
      if (!input.current?.value) setAnchor(about);
      setQuestion((current) => current || q);
    } finally {
      setAsking(null);
    }
  };

  // Threads: answers branch into follow-ups; a missing parent makes a root.
  const ids = new Set(history.map((q) => q.id));
  const roots = history.filter((q) => !q.parent || !ids.has(q.parent));
  const children = new Map<string, QaRecord[]>();
  for (const q of history)
    if (q.parent && ids.has(q.parent)) children.set(q.parent, [...(children.get(q.parent) ?? []), q]);

  return (
    <aside className="chat" aria-label="Ask the book">
      <div className="source-head">
        <h3>Ask the book</h3>
        <button
          className="btn ghost icon-btn"
          aria-label="Collapse chat"
          title="Collapse"
          onClick={onClose}
        >
          <PanelRightClose size={16} />
        </button>
      </div>
      <div className="chat-body" ref={body}>
        {history.length === 0 && !asking && (
          <p className="chat-empty">
            Something unclear? Ask about it. Answers come only from this
            chapter, with the passages they rely on.
          </p>
        )}
        {roots.map((root) => (function thread(qa: QaRecord, depth: number): ReactNode {
          return (
          <div key={qa.id} className={depth ? "qa-branch" : undefined}>
<div className="qa">
            {qa.anchor && <blockquote className="qa-anchor">{qa.anchor}</blockquote>}
            <p className="qa-q">{qa.question}</p>
            <div className={`qa-a ${qa.answer.answered ? "" : "abstain"}`}>
              {qa.answer.paragraphs.map((p, j) => (
                <p key={j}>{p}</p>
              ))}
              {qa.answer.quotes.map((q, j) => (
                <figure className="qa-quote" key={j}>
                  <blockquote>{q.text}</blockquote>
                  <footer>
                    {q.verified ? (
                      <span className="badge good">
                        <Check size={12} strokeWidth={3} /> Found in the book
                      </span>
                    ) : (
                      <Tip text="The exact wording wasn't found in the chapter text. Treat it as a paraphrase.">
                        <span className="badge warn" tabIndex={0}>
                          <TriangleAlert size={12} /> Not found word-for-word
                        </span>
                      </Tip>
                    )}
                    {q.verified && q.page != null && (
                      <button
                        className="badge link"
                        onClick={() => onSource(q.page)}
                      >
                        {Cap(unit)} {q.page} <ArrowRight size={12} />
                      </button>
                    )}
                  </footer>
                </figure>
              ))}
            </div>
            {onAmend && qa.answer.answered && (
              <div className="qa-add">
                {added.has(qa.question) ? (
                  <span className="muted">
                    <Check size={12} strokeWidth={3} /> Added to the lesson
                  </span>
                ) : (
                  <button
                    className="btn"
                    disabled={adding !== null}
                    onClick={() => add(qa.question)}
                  >
                    <Plus size={13} />{" "}
                    {adding === qa.question ? "Adding…" : "Add to lesson"}
                  </button>
                )}
              </div>
            )}
                      <div className="qa-follow">
              <button className="link-btn" onClick={() => (setReplyTo(qa), input.current?.focus())}>
                <CornerDownRight size={12} /> Follow up
              </button>
            </div>
          </div>
          {(children.get(qa.id) ?? []).map((c) => thread(c, depth + 1))}
          </div>
          );
        })(root, 0))}
        {asking && (
          <div className="qa">
            <p className="qa-q">{asking}</p>
            <div className="qa-a typing" role="status">
              Reading the chapter…
            </div>
          </div>
        )}
        {problem && <p className="problem">{problem}</p>}
      </div>
      {(replyTo || anchor) && (
        <div className="reply-to">
          <CornerDownRight size={12} aria-hidden />
          <span>{replyTo ? `Following up on: ${replyTo.question}` : `About: “${anchor}”`}</span>
          <button className="btn ghost icon-btn" aria-label="Ask a new question instead" onClick={() => (setReplyTo(null), setAnchor(null))}>
            ×
          </button>
        </div>
      )}
      <div className="chat-input">
        <textarea
          ref={input}
          value={question}
          rows={2}
          maxLength={1000}
          aria-label="Your question"
          placeholder={concept === null ? "Ask about this chapter…" : "Ask about this concept…"}
          onChange={(e) => setQuestion(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.shiftKey) {
              e.preventDefault();
              ask();
            }
          }}
        />
        <MicButton onText={(t) => setQuestion((q) => (q ? `${q} ${t}` : t))} onError={(e) => setProblem(errorText(e))} />
        <button
          className="btn primary"
          disabled={!!asking || !question.trim()}
          onClick={() => ask()}
        >
          Ask
        </button>
      </div>
    </aside>
  );
}

export function SourceDrawer({
  pages,
  focus,
  find,
  onClose,
}: {
  pages: SourcePage[] | null;
  focus: number | null;
  /** The cited words, marked on the focused page. */
  find: string | null;
  onClose: () => void;
}) {
  const body = useRef<HTMLDivElement>(null);
  const unit = useContext(Unit);
  useEffect(() => {
    if (focus === null || !pages) return;
    const el = body.current?.querySelector<HTMLElement>(
      `[data-page="${focus}"]`,
    );
    if (el) {
      (el.querySelector("mark.cited") ?? el).scrollIntoView({ behavior: "smooth", block: find ? "center" : "start" });
      el.classList.remove("flash");
      void el.offsetWidth;
      el.classList.add("flash");
    }
  }, [focus, find, pages]);
  return (
    <aside className="source" aria-label="Original text">
      <div className="source-head">
        <h3>Original text</h3>
        <button
          className="btn ghost icon-btn"
          aria-label="Close original text"
          onClick={onClose}
        >
          ×
        </button>
      </div>
      <div className="source-body" ref={body}>
        {!pages ? (
          <p className="hint">Loading…</p>
        ) : pages.every((p) => !p.text.trim()) ? (
          <p className="hint">The book's text isn't here. Add the same book file to your library to see it.</p>
        ) : (
          pages.map((p) => (
            <div className="source-page" key={p.page} data-page={p.page}>
              <div className="pno">
                {Cap(unit)} {p.page}
              </div>
              <p>
                {find && p.page === focus
                  ? marked(p.text, [], () => {}, [{ key: "cited", text: find, wrap: (t) => <mark className="cited">{t}</mark> }])
                  : p.text}
              </p>
            </div>
          ))
        )}
      </div>
    </aside>
  );
}

/** Where a claim comes from: verified passages to open, or an honest label. */
export function Sources({
  evidence,
  corrected,
  onSource,
}: {
  evidence?: Evidence[];
  corrected?: boolean;
  onSource: (page?: number | null, find?: string) => void;
}) {
  const unit = useContext(Unit);
  return (
    <div className="sources">
      {corrected && (
        <Tip text="You corrected this. The earlier version is kept in the lesson's history.">
          <span className="badge accent" tabIndex={0}>
            <Check size={11} strokeWidth={3} /> Corrected by you
          </span>
        </Tip>
      )}
      {evidence?.length ? (
        evidence.map((e, i) => (
          <button
            key={i}
            className="badge link"
            title={`“${e.text}”`}
            onClick={() => onSource(e.page, e.text)}
          >
            <BookOpen size={11} /> {e.page != null ? `${Cap(unit)} ${e.page}` : "In the chapter"}
          </button>
        ))
      ) : (
        <Tip text="No passage in the chapter was cited for this. It is the AI's reading of the book, so check it against the text.">
          <span className="badge ai" tabIndex={0}>
            <Sparkles size={11} /> Interpretation
          </span>
        </Tip>
      )}
    </div>
  );
}

/** Speak instead of typing, with the speech model picked in Settings > Voice. Hidden without one. */
export function MicButton({ onText, onError }: { onText: (text: string) => void; onError: (e: unknown) => void }) {
  const [state, setState] = useState<"idle" | "on" | "busy">("idle");
  const rec = useRef<Awaited<ReturnType<typeof record>> | null>(null);
  useEffect(() => () => rec.current?.cancel(), []);
  if (!voicePrefs().stt) return null;
  const toggle = async () => {
    try {
      if (state === "idle") {
        rec.current = await record();
        setState("on");
      } else if (state === "on" && rec.current) {
        setState("busy");
        const text = await rec.current.stop();
        rec.current = null;
        if (text) onText(text);
        setState("idle");
      }
    } catch (e) {
      rec.current?.cancel();
      rec.current = null;
      setState("idle");
      onError(e);
    }
  };
  return (
    <button
      type="button"
      className={`btn ghost icon-btn mic ${state === "on" ? "recording" : ""}`}
      aria-label={state === "on" ? "Stop and write down what I said" : "Answer by voice"}
      title={state === "on" ? "Stop" : "Answer by voice"}
      disabled={state === "busy"}
      aria-pressed={state === "on"}
      onClick={toggle}
    >
      {state === "busy" ? <Loader2 size={15} className="spin" /> : state === "on" ? <Square size={13} /> : <Mic size={15} />}
    </button>
  );
}

