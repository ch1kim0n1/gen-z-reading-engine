import Help from "./Help";
import Start from "./Start";
import { CircleDashed, RotateCcw, Search, UserRound } from "lucide-react";
import { useEffect, useState } from "react";
import { api, type AcceptedSource, type ConceptState, type KnowledgeView, type Mastery } from "./api";
import { BookWorld, Cover } from "./App";
import { wave } from "./Charts";
import { MASTERY_LABEL } from "./Lesson";
import { Phase } from "./Phase";

/*
 * The knowledge profile (M04) and what to study next (M05), across all books.
 * Global view, so it stays in the cosmic shell. Mastery comes from evidence
 * only: reading is "explored", not "known". No points, levels or streaks.
 * Drawn as a sky: each chapter a constellation, each concept a moon phase. A filter picks out one state and lists those concepts.
 */

/** Filters, in the order a learner acts on them. */
const FILTERS: { key: string; states: Mastery[]; phase?: Mastery; title: string; note: string }[] = [
  { key: "all", states: [], title: "All", note: "" },
  {
    key: "shaky",
    states: ["review_suggested", "developing"],
    phase: "review_suggested",
    title: "Needs practice",
    note: "Your answers or checks show this needs another look.",
  },
  { key: "read", states: ["explored"],
    phase: "explored", title: "Read", note: "No evidence either way until you take a short check." },
  {
    key: "known",
    states: ["demonstrated"],
    phase: "demonstrated",
    title: "Demonstrated",
    note: "A rubric check, or quizzes plus a solid teach-back, showed you understand these.",
  },
  { key: "new", states: ["unseen"],
    phase: "unseen", title: "Not started", note: "Mapped, not opened yet." },
];

export function Knowledge({
  onOpen,
  onReview,
  onProfile,
  onDiscover,
  onLibrary,
  fail,
}: {
  onLibrary: () => void;
  onOpen: (c: ConceptState) => void;
  onReview: () => void;
  onProfile: () => void;
  /** Look for outside sources on a topic no book covers. */
  onDiscover: (topic: string, why: string) => void;
  fail: (e: unknown) => void;
}) {
  const [k, setK] = useState<KnowledgeView | null>(null);
  const [due, setDue] = useState(0);
  const [accepted, setAccepted] = useState<AcceptedSource[]>([]);
  const [filter, setFilter] = useState("all");
  useEffect(() => {
    api.knowledgeProfile().then(setK, fail);
    api.acceptedSources().then(setAccepted, fail);
    api.reviewDue().then(
      (r) => setDue(r.due),
      () => {},
    );
  }, [fail]);
  if (!k) return <div className="reader-loading">Reading your evidence…</div>;

  const count = (states: Mastery[]) => k.concepts.filter((c) => states.includes(c.mastery)).length;
  const active = FILTERS.find((f) => f.key === filter) ?? FILTERS[0];
  const lit = (c: ConceptState) => !active.states.length || active.states.includes(c.mastery);

  // Book -> chapter -> concepts, in reading order.
  const books = new Map<string, { title: string; chapters: Map<number, ConceptState[]> }>();
  for (const c of [...k.concepts].sort((a, b) => a.chapter - b.chapter || a.index - b.index)) {
    const b = books.get(c.book_id) ?? { title: c.book_title, chapters: new Map() };
    b.chapters.set(c.chapter, [...(b.chapters.get(c.chapter) ?? []), c]);
    books.set(c.book_id, b);
  }

  const [first, ...rest] = k.next;
  const why = (reasons: string[]) => (reasons.length ? reasons.join(" ") : "Not started yet, and nothing it needs is missing.");

  return (
    <div className="page knowledge">
      <div className="hero hero-row">
        <div>
          <h1>What you know <Help of="knowledge" /></h1>
          <p>
            {k.concepts.length > 0 && `${count(["demonstrated"])} of ${k.concepts.length} concepts demonstrated. `}Reading a lesson
            counts as read; only a check counts as demonstrated.
          </p>
        </div>
        <div className="hero-actions">
          <button className="btn ghost" onClick={onProfile}>
            <UserRound size={13} /> Edit your profile
          </button>
          <button className="btn" onClick={onReview} disabled={due === 0}>
            <RotateCcw size={13} /> {due ? `Review now (${due} due)` : "Nothing due for review"}
          </button>
        </div>
      </div>
      {k.concepts.length === 0 && <Start title="Nothing to show yet" then="Read a lesson and take its check, and what you know appears here" onLibrary={onLibrary} />}

      <section>
        <h2 className="shelf-name">Study next</h2>
        {!first ? (
          <p className="muted">
            {k.concepts.length
              ? "Everything mapped so far is demonstrated."
              : "Map a chapter's concepts and suggestions show up here."}
          </p>
        ) : (
          <>
            <BookWorld key={first.concept.book_id} bookId={first.concept.book_id} className="resume-main next-step">
              <Cover bookId={first.concept.book_id} title={first.concept.book_title} />
              <div className="resume-text">
                <p className="resume-book">{first.concept.book_title}</p>
                <h3>{first.concept.title}</h3>
                <p className="resume-chapter">{why(first.reasons)}</p>
                <div className="next-row">
                  <button className="btn primary" onClick={() => onOpen(first.concept)}>
                    Open lesson
                  </button>
                  <Phase mastery={first.concept.mastery} size={18} />
                </div>
              </div>
            </BookWorld>
            {rest.length > 0 && (
              <div className="next-rest">
                {rest.map((s) => (
                  <button key={s.concept.id} className="continue-card" onClick={() => onOpen(s.concept)}>
                    <span aria-hidden>
                      <Cover bookId={s.concept.book_id} title={s.concept.book_title} />
                    </span>
                    <span className="continue-text">
                      <strong>{s.concept.title}</strong>
                      <span className="sr-only">{s.concept.book_title}</span>
                      <span className="muted why">{why(s.reasons)}</span>
                      <Phase mastery={s.concept.mastery} />
                    </span>
                  </button>
                ))}
              </div>
            )}
          </>
        )}
      </section>

      {k.concepts.length > 0 && (
        <section>
          <h2 className="shelf-name">Your sky</h2>
          <p className="muted">Each moon shows its state: Not started, Read, Needs practice, or Demonstrated. The filters group these states.</p>
          <div className="chips" role="group" aria-label="Show concepts by state">
            {FILTERS.map((f) => (
              <button
                key={f.key}
                className={`chip${f.key === filter ? " on" : ""}`}
                aria-pressed={f.key === filter}
                onClick={() => setFilter(f.key)}
              >
                {f.phase && (
                  <span aria-hidden>
                    <Phase mastery={f.phase} label={false} />
                  </span>
                )}
                {f.title} <span className="count">{f.states.length ? count(f.states) : k.concepts.length}</span>
              </button>
            ))}
          </div>
          <div className="sky-map">
            {[...books.entries()].map(([id, b]) => (
              <SkyBook key={id} id={id} title={b.title} chapters={b.chapters} lit={lit} onOpen={onOpen} />
            ))}
          </div>
          {active.states.length > 0 && (
            <>
              <p className="muted sky-note">{active.note}</p>
              <div className="knowledge-list">
                {k.concepts.filter(lit).map((c) => (
                  <button key={c.id} className={`knowledge-chip ${c.mastery}`} onClick={() => onOpen(c)}>
                    <strong>{c.title}</strong>
                    <span className="knowledge-meta">
                      <span className="muted">{c.book_title}</span>
                      <Phase mastery={c.mastery} label={c.mastery === "review_suggested"} />
                    </span>
                  </button>
                ))}
              </div>
            </>
          )}
        </section>
      )}

      {k.missing.length > 0 && (
        <section>
          <h2 className="shelf-name">
            Not covered by your books <span className="count">{k.missing.length}</span>
          </h2>
          <p className="muted lead">Your learning paths need these, but no book in your library teaches them.</p>
          <ul className="dark-stars">
            {k.missing.map((m) => (
              <li key={m.topic}>
                <CircleDashed size={20} aria-hidden />
                <span>
                  <strong>{m.topic}</strong>
                  <span className="muted">{m.why}</span>
                  <span className="muted">For the path "{m.path}".</span>
                </span>
                <button className="btn" onClick={() => onDiscover(m.topic, m.why)}>
                  <Search size={13} /> Find sources
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}

      {accepted.length > 0 && (
        <details className="setting">
          <summary>Outside sources you accepted ({accepted.length})</summary>
          <p className="muted lead">Books and papers from outside your library, kept apart from what your books say.</p>
          <ul className="audio-list">
            {accepted.map((a) => (
              <li key={a.record_id}>
                <button className="btn ghost" onClick={() => onDiscover(a.topic, "")}>
                  {a.source.title}
                </button>
                <span className="muted small">
                  {a.source.by}, for {a.topic}
                </span>
              </li>
            ))}
          </ul>
        </details>
      )}
    </div>
  );
}

/** One book's chapters as constellations. The line under the title names the star under the pointer or the focus. */
function SkyBook({
  id,
  title,
  chapters,
  lit,
  onOpen,
}: {
  id: string;
  title: string;
  chapters: Map<number, ConceptState[]>;
  lit: (c: ConceptState) => boolean;
  onOpen: (c: ConceptState) => void;
}) {
  const [over, setOver] = useState<ConceptState | null>(null);
  const all = [...chapters.values()].flat();
  return (
    <div className="sky-book" onPointerLeave={() => setOver(null)} onBlur={() => setOver(null)}>
      <Cover bookId={id} title={title} />
      <div>
        <div className="sky-head">
          <h3>{title}</h3>
          {/* Every star already carries its own name, so a screen reader needs no second one. */}
          <p className="muted" aria-hidden={!!over}>
            {over ? (
              <>
                <Phase mastery={over.mastery} /> <strong>{over.title}</strong>
              </>
            ) : (
              `${all.filter((c) => c.mastery === "demonstrated").length} of ${all.length} demonstrated`
            )}
          </p>
        </div>
        <div className="sky-chapters">
          {[...chapters.entries()].map(([ch, cs]) => (
            <SkyChapter key={ch} n={ch + 1} cs={cs} lit={lit} onOpen={onOpen} onOver={setOver} />
          ))}
        </div>
      </div>
    </div>
  );
}

function SkyChapter({
  n,
  cs,
  lit,
  onOpen,
  onOver,
}: {
  n: number;
  cs: ConceptState[];
  lit: (c: ConceptState) => boolean;
  onOpen: (c: ConceptState) => void;
  onOver: (c: ConceptState) => void;
}) {
  const y = wave(cs[0].id);
  // shortcut: a chapter plan has at most 12 concepts, which fit a 300 px wide window this close together.
  const step = cs.length > 8 ? 25 : 36;
  const at = (i: number): [number, number] => [14 + i * step, 14 + Math.round(y(i) * 22)];
  return (
    <div className="sky-chapter" role="group" aria-label={`Chapter ${n}`}>
      <div className="sky-stars" style={{ width: 28 + (cs.length - 1) * step }}>
        <svg aria-hidden>
          <polyline points={cs.map((_, i) => at(i).join(",")).join(" ")} />
        </svg>
        {cs.map((c, i) => (
          <button
            key={c.id}
            className={`sky-star${lit(c) ? "" : " dim"}`}
            style={{ left: at(i)[0], top: at(i)[1] }}
            aria-label={`${c.title}, ${MASTERY_LABEL[c.mastery]}`}
            onPointerEnter={() => onOver(c)}
            onFocus={() => onOver(c)}
            onClick={() => onOpen(c)}
          >
            <Phase mastery={c.mastery} size={18} label={false} />
          </button>
        ))}
      </div>
      <span className="sky-ch" aria-hidden>
        Chapter {n}
      </span>
    </div>
  );
}
