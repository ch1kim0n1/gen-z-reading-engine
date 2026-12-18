import { ArrowRight, CircleDashed, RotateCcw, Search, UserRound } from "lucide-react";
import { useEffect, useState } from "react";
import { api, type AcceptedSource, type ConceptState, type KnowledgeView, type Mastery } from "./api";
import { Legend, Ring, type Part } from "./Charts";
import { MASTERY_LABEL } from "./Lesson";
import { Phase } from "./Phase";

/*
 * The knowledge profile (M04) and what to study next (M05), across all books.
 * Global view, so it stays in the cosmic shell. Mastery comes from evidence
 * only: reading is "explored", not "known". No points, levels or streaks.
 * Drawn as a sky: each book a band, each chapter a constellation, each concept
 * a moon phase. A filter picks out one state and lists those concepts.
 */

/** Filters, in the order a learner acts on them. */
const FILTERS: { key: string; states: Mastery[]; title: string; note: string }[] = [
  { key: "all", states: [], title: "All", note: "" },
  {
    key: "shaky",
    states: ["review_suggested", "developing"],
    title: "Not solid yet",
    note: "Your answers or checks say these haven't settled.",
  },
  { key: "read", states: ["explored"], title: "Read, not checked", note: "No evidence either way until you take a short check." },
  {
    key: "known",
    states: ["demonstrated"],
    title: "Demonstrated",
    note: "A rubric check, or quizzes plus a solid teach-back, showed you understand these.",
  },
  { key: "new", states: ["unseen"], title: "Not started", note: "Mapped, not opened yet." },
];

export function Knowledge({
  onOpen,
  onReview,
  onProfile,
  onDiscover,
  fail,
}: {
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
  const parts: Part[] = [
    { value: count(["demonstrated"]), tone: "good", label: "Demonstrated" },
    { value: count(["review_suggested", "developing"]), tone: "gold", label: "Not solid yet" },
    { value: count(["explored"]), tone: "dim", label: "Read, not checked" },
    { value: count(["unseen"]), tone: "faint", label: "Not started" },
  ];
  const active = FILTERS.find((f) => f.key === filter) ?? FILTERS[0];
  const lit = (c: ConceptState) => !active.states.length || active.states.includes(c.mastery);

  // Book -> chapter -> concepts, in reading order.
  const books = new Map<string, { title: string; chapters: Map<number, ConceptState[]> }>();
  for (const c of [...k.concepts].sort((a, b) => a.chapter - b.chapter || a.index - b.index)) {
    const b = books.get(c.book_id) ?? { title: c.book_title, chapters: new Map() };
    b.chapters.set(c.chapter, [...(b.chapters.get(c.chapter) ?? []), c]);
    books.set(c.book_id, b);
  }

  return (
    <section className="stats knowledge">
      <h1>What you know</h1>
      <p className="muted">
        From what you have read, answered and checked, across all your books. Reading a lesson counts as explored; only a check
        counts as known.
      </p>

      <div className="hero-card knowledge-hero">
        <Ring parts={parts} size={148} stroke={12} label={`${parts[0].value} of ${k.concepts.length} concepts known`}>
          <strong>{parts[0].value}</strong>
          <span className="muted">of {k.concepts.length} known</span>
        </Ring>
        <Legend parts={parts} />
        <div className="knowledge-actions">
          <button className="btn" onClick={onReview} disabled={due === 0}>
            <RotateCcw size={13} /> {due ? `Review now (${due} due)` : "Nothing due for review"}
          </button>
          <button className="btn ghost" onClick={onProfile}>
            <UserRound size={13} /> Edit your profile
          </button>
        </div>
      </div>

      <section className="stats-block">
        <h2>Study next</h2>
        {k.next.length === 0 ? (
          <p className="muted">
            {k.concepts.length
              ? "Everything mapped so far is demonstrated."
              : "Map a chapter's concepts and suggestions show up here."}
          </p>
        ) : (
          <div className="next-cards">
            {k.next.map((s) => (
              <button key={s.concept.id} className="next-card" onClick={() => onOpen(s.concept)}>
                <Phase mastery={s.concept.mastery} size={30} label={false} />
                <strong>{s.concept.title}</strong>
                <span className="muted">
                  {s.concept.book_title} · {MASTERY_LABEL[s.concept.mastery]}
                </span>
                <span className="reasons">
                  {(s.reasons.length ? s.reasons : ["Not started yet, and nothing it needs is missing."]).map((r, j) => (
                    <span key={j}>{r}</span>
                  ))}
                </span>
                <ArrowRight size={14} className="muted next-go" />
              </button>
            ))}
          </div>
        )}
      </section>

      {k.concepts.length > 0 && (
        <section className="stats-block">
          <h2>Your sky</h2>
          <div className="chips" role="group" aria-label="Show concepts by state">
            {FILTERS.map((f) => (
              <button
                key={f.key}
                className={`chip${f.key === filter ? " on" : ""}`}
                aria-pressed={f.key === filter}
                onClick={() => setFilter(f.key)}
              >
                {f.title} <span className="count">{f.states.length ? count(f.states) : k.concepts.length}</span>
              </button>
            ))}
          </div>
          <div className="sky-map">
            {[...books.entries()].map(([id, b]) => (
              <div key={id} className="sky-book">
                <h3>{b.title}</h3>
                <div className="sky-chapters">
                  {[...b.chapters.entries()].map(([ch, cs]) => (
                    <div key={ch} className="sky-chapter">
                      <span className="sky-ch">Ch. {ch + 1}</span>
                      <div className="sky-stars">
                        {cs.map((c) => (
                          <button
                            key={c.id}
                            className={`sky-star${lit(c) ? "" : " dim"}`}
                            title={`${c.title}: ${MASTERY_LABEL[c.mastery]}`}
                            aria-label={`${c.title}, ${MASTERY_LABEL[c.mastery]}`}
                            onClick={() => onOpen(c)}
                          >
                            <Phase mastery={c.mastery} size={20} label={false} />
                          </button>
                        ))}
                      </div>
                    </div>
                  ))}
                </div>
              </div>
            ))}
          </div>
          {active.states.length > 0 && (
            <>
              <p className="muted small sky-note">{active.note}</p>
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
        <section className="stats-block">
          <h2>
            Not covered by your books <span className="count">{k.missing.length}</span>
          </h2>
          <p className="muted small">Your learning paths need these, but no book in your library teaches them.</p>
          <div className="dark-stars">
            {k.missing.map((m) => (
              <div key={m.topic} className="dark-star">
                <CircleDashed size={26} aria-hidden />
                <strong>{m.topic}</strong>
                {m.why && <span>{m.why}</span>}
                <span className="muted">Path "{m.path}"</span>
                <button className="btn" onClick={() => onDiscover(m.topic, m.why)}>
                  <Search size={13} /> Find sources
                </button>
              </div>
            ))}
          </div>
        </section>
      )}

      {accepted.length > 0 && (
        <section className="stats-block">
          <h2>
            Outside sources you accepted <span className="count">{accepted.length}</span>
          </h2>
          <p className="muted small">Books and papers from outside your library, kept apart from what your books say.</p>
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
        </section>
      )}
    </section>
  );
}
