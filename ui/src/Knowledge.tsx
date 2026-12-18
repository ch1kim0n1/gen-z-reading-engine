import { ArrowRight, RotateCcw, UserRound } from "lucide-react";
import { useEffect, useState } from "react";
import { api, type ConceptState, type KnowledgeView, type Mastery } from "./api";
import { Phase } from "./Phase";

/*
 * The knowledge profile (M04) and what to study next (M05), across all books.
 * Global view, so it stays in the cosmic shell. Mastery comes from evidence
 * only: reading is "explored", not "known". No points, levels or streaks.
 */

/** Groups, in the order a learner acts on them. */
const GROUPS: { states: Mastery[]; title: string; note: string }[] = [
  { states: ["review_suggested", "developing"], title: "Not solid yet", note: "Your answers or checks say these haven't settled." },
  { states: ["explored"], title: "Read, not checked", note: "No evidence either way until you take a short check." },
  { states: ["demonstrated"], title: "Demonstrated", note: "A rubric check, or quizzes plus a solid teach-back, showed you understand these." },
];

export function Knowledge({
  onOpen,
  onReview,
  onProfile,
  fail,
}: {
  onOpen: (c: ConceptState) => void;
  onReview: () => void;
  onProfile: () => void;
  fail: (e: unknown) => void;
}) {
  const [k, setK] = useState<KnowledgeView | null>(null);
  const [due, setDue] = useState(0);
  useEffect(() => {
    api.knowledgeProfile().then(setK, fail);
    api.reviewDue().then((r) => setDue(r.due), () => {});
  }, [fail]);
  if (!k) return <div className="reader-loading">Reading your evidence…</div>;

  const unseen = k.concepts.filter((c) => c.mastery === "unseen").length;
  return (
    <section className="stats knowledge">
      <h1>What you know</h1>
      <p className="muted">
        From what you have read, answered and checked, across all your books. Reading a lesson counts as explored; only a check
        counts as known.
      </p>

      <div className="row knowledge-actions">
        <button className="btn" onClick={onReview} disabled={due === 0}>
          <RotateCcw size={13} /> {due ? `Review now (${due} due)` : "Nothing due for review"}
        </button>
        <button className="btn ghost" onClick={onProfile}>
          <UserRound size={13} /> Edit your profile
        </button>
      </div>

      <section className="stats-block">
        <h2>Study next</h2>
        {k.next.length === 0 ? (
          <p className="muted">{k.concepts.length ? "Everything mapped so far is demonstrated." : "Map a chapter's concepts and suggestions show up here."}</p>
        ) : (
          k.next.map((s) => (
            <button key={s.concept.id} className="stats-book knowledge-next" onClick={() => onOpen(s.concept)}>
              <span className="stats-book-title">
                <strong>{s.concept.title}</strong>
                <span className="knowledge-meta">
                  <span className="muted">{s.concept.book_title}</span>
                  <Phase mastery={s.concept.mastery} />
                </span>
                <ul className="reasons">
                  {(s.reasons.length ? s.reasons : ["Not started yet, and nothing it needs is missing."]).map((r) => (
                    <li key={r}>{r}</li>
                  ))}
                </ul>
              </span>
              <ArrowRight size={14} className="muted" />
            </button>
          ))
        )}
      </section>

      {GROUPS.map((g) => {
        const list = k.concepts.filter((c) => g.states.includes(c.mastery));
        if (!list.length) return null;
        return (
          <section key={g.title} className="stats-block">
            <h2>
              {g.title} <span className="count">{list.length}</span>
            </h2>
            <p className="muted small">{g.note}</p>
            <div className="knowledge-list">
              {list.map((c) => (
                <button key={c.id} className={`knowledge-chip ${c.mastery}`} onClick={() => onOpen(c)}>
                  <strong>{c.title}</strong>
                  <span className="knowledge-meta">
                    <span className="muted">{c.book_title}</span>
                    <Phase mastery={c.mastery} label={c.mastery === "review_suggested"} />
                  </span>
                </button>
              ))}
            </div>
          </section>
        );
      })}

      {k.missing.length > 0 && (
        <section className="stats-block">
          <h2>
            Not covered by your books <span className="count">{k.missing.length}</span>
          </h2>
          <p className="muted small">Your learning paths need these, but no book in your library teaches them.</p>
          <ul className="facts">
            {k.missing.map((m) => (
              <li key={m.topic}>
                <strong>{m.topic}</strong>
                {m.why ? `: ${m.why}` : ""} <span className="muted">(path "{m.path}")</span>
              </li>
            ))}
          </ul>
        </section>
      )}

      {unseen > 0 && (
        <p className="muted small">
          {unseen} mapped concept{unseen === 1 ? "" : "s"} not started yet.
        </p>
      )}
    </section>
  );
}
