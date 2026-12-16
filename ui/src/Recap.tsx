import { CheckCircle2, Circle, CircleDashed, Printer } from "lucide-react";
import { useEffect, useState } from "react";
import { api, quizStatus, useProgress, type ChapterPlan, type Lesson, type Outline } from "./api";

/**
 * One-page recap of a chapter: summary, every concept with its status and
 * first-try quiz score, and a few key quotes checked against the book.
 * "Save as PDF" uses the system print dialog; print CSS keeps just this card.
 */
export function Recap({ bookId, chapter, fail }: { bookId: string; chapter: number; fail: (e: unknown) => void }) {
  const [data, setData] = useState<{ outline: Outline; plan: ChapterPlan; lessons: (Lesson | null)[] } | null>(null);
  const [progress] = useProgress(bookId);

  useEffect(() => {
    Promise.all([api.outline(bookId), api.chapterPlan(bookId, chapter), api.chapterLessons(bookId, chapter)]).then(
      ([outline, plan, lessons]) => setData({ outline, plan, lessons }),
      fail,
    );
  }, [bookId, chapter, fail]);

  if (!data || !progress) return <div className="reader-loading">Putting the recap together…</div>;
  const { outline, plan, lessons } = data;
  const ch = outline.chapters[chapter];
  const rows = plan.concepts.map((c, k) => {
    const key = `${chapter}/${k}`;
    const lesson = lessons[k];
    const score = lesson ? quizStatus(lesson.blocks, progress.quiz, key) : null;
    const state = progress.passed.includes(key) ? "done" : progress.done.includes(key) ? "pending" : "";
    return { c, score, state };
  });
  // One verified quote per concept, at most three.
  const quotes = lessons
    .map((l) => l?.blocks.find((b) => b.type === "quote" && b.verified))
    .filter((b): b is Extract<NonNullable<typeof b>, { type: "quote" }> => !!b)
    .slice(0, 3);
  const totals = rows.reduce(
    (t, r) => ({ right: t.right + (r.score?.firstTry ?? 0), all: t.all + (r.score?.answered ? r.score.total : 0) }),
    { right: 0, all: 0 },
  );
  const complete = rows.filter((r) => r.state === "done").length;

  return (
    <div className="recap-page">
      <div className="recap-actions no-print">
        <button className="btn primary" onClick={() => window.print()}>
          <Printer size={14} /> Save as PDF
        </button>
      </div>
      <article className="recap glass">
        <div className="eyebrow">
          {outline.title} · Chapter {chapter + 1}
        </div>
        <h1>{ch?.title}</h1>
        <p className="summary">{plan.summary}</p>

        <div className="recap-stats">
          <div>
            <strong>
              {complete}/{rows.length}
            </strong>
            <span>concepts complete</span>
          </div>
          <div>
            <strong>{totals.all ? `${Math.round((totals.right / totals.all) * 100)}%` : "–"}</strong>
            <span>quiz answers right first try</span>
          </div>
        </div>

        <h3>Concepts</h3>
        <ul className="recap-concepts">
          {rows.map(({ c, score, state }, k) => (
            <li key={k} className={state}>
              {state === "done" ? (
                <CheckCircle2 size={16} aria-label="Complete" />
              ) : state === "pending" ? (
                <CircleDashed size={16} aria-label="Quizzes left" />
              ) : (
                <Circle size={16} aria-label="Not started" />
              )}
              <div>
                <strong>{c.title}</strong>
                <p>{c.why}</p>
              </div>
              <span className="recap-score">
                {score && score.total > 0 && score.answered > 0 ? `${score.firstTry}/${score.total} first try` : ""}
              </span>
            </li>
          ))}
        </ul>

        {quotes.length > 0 && (
          <>
            <h3>In the author's words</h3>
            {quotes.map((q, i) => (
              <blockquote key={i} className="recap-quote">
                “{q.text}”{q.page ? <cite> p. {q.page}</cite> : null}
              </blockquote>
            ))}
          </>
        )}
      </article>
    </div>
  );
}
