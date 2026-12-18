import { ArrowRight, BookOpen, Link2, MessageCircleQuestion, Mountain, NotebookPen, RotateCcw, Target } from "lucide-react";
import { useEffect, useState } from "react";
import { api, type BookCard, type EvaluationView, type Galaxy, type Progress } from "./api";
import { Bars, Columns, Legend, Ring, Waffle, type Part } from "./Charts";
import type { LucideIcon } from "lucide-react";

/*
 * What you have read and what you have shown you understand, from data the app
 * already keeps. Explored (read to the end) and completed (quizzes passed) stay
 * separate. No streaks, levels or badges (rules.md, UI-UX-DESIGN UX19).
 * ponytail: no reading time; nothing records it yet.
 */

type Data = {
  books: BookCard[];
  galaxy: Galaxy;
  progress: Map<string, Progress>;
  due: number;
  evaluation: EvaluationView;
};

const pct = (a: number, b: number) => (b ? Math.round((a / b) * 100) : 0);

export function Stats({ onBook, fail }: { onBook: (id: string, title: string) => void; fail: (e: unknown) => void }) {
  const [d, setD] = useState<Data | null>(null);
  useEffect(() => {
    (async () => {
      const [books, galaxy, review, evaluation] = await Promise.all([
        api.books(),
        api.galaxy(),
        api.reviewDue(),
        api.lessonEvaluation(),
      ]);
      const progress = new Map(await Promise.all(books.map(async (b) => [b.id, await api.getProgress(b.id)] as const)));
      setD({ books, galaxy, progress, due: review.due, evaluation });
    })().catch(fail);
  }, [fail]);
  if (!d) return <div className="reader-loading">Counting…</div>;

  const planets = d.galaxy.books.flatMap((b) => b.planets.map((p) => ({ ...p, book: b.title })));
  // Same counts as the per-book rows below.
  const completed = d.books.reduce((n, b) => n + b.passed, 0);
  const read = [...d.progress.values()].reduce((n, p) => n + p.done.length, 0);
  const explored = Math.max(0, read - completed);
  // Book totals are estimates until every chapter is mapped; never fewer than what was read.
  const total = Math.max(
    d.books.reduce((n, b) => n + b.concepts, 0),
    completed + explored,
  );
  const about = d.books.some((b) => b.estimated) ? "about " : "";
  const quizzes = planets.reduce((n, p) => n + p.quizzes, 0);
  const firstTry = planets.reduce((n, p) => n + p.first_try, 0);
  const questions = planets.reduce((n, p) => n + p.questions, 0);
  const notes = planets.reduce((n, p) => n + p.notes, 0);
  const depth = [1, 2, 3].map((lvl) => planets.filter((p) => p.difficulty === lvl).length);
  const coverage: Part[] = [
    { value: completed, tone: "good", label: "Completed" },
    { value: explored, tone: "gold", label: "Read, quiz open" },
    {
      value: Math.max(0, total - completed - explored),
      tone: "faint",
      label: "Not started",
    },
  ];

  // A few plain facts, only when there is enough behind them.
  const facts: [LucideIcon, string][] = [];
  const degree = new Map<string, number>();
  for (const l of d.galaxy.links) for (const id of [l.from, l.to]) degree.set(id, (degree.get(id) ?? 0) + 1);
  const hub = planets.reduce<(typeof planets)[number] | null>(
    (best, p) => ((degree.get(p.id) ?? 0) > (best ? (degree.get(best.id) ?? 0) : 0) ? p : best),
    null,
  );
  if (hub && (degree.get(hub.id) ?? 0) >= 3)
    facts.push([
      Link2,
      `"${hub.title}" (${hub.book}) connects to ${degree.get(hub.id)} other ideas, more than any other concept you have completed.`,
    ]);
  const asked = planets.reduce<(typeof planets)[number] | null>(
    (best, p) => (p.questions > (best?.questions ?? 0) ? p : best),
    null,
  );
  if (asked && asked.questions >= 2)
    facts.push([MessageCircleQuestion, `You asked the most about "${asked.title}": ${asked.questions} questions.`]);
  const chapters = new Map<string, { title: string; q: number; f: number }>();
  for (const p of planets) {
    const key = `${p.book} · ${p.chapter_title || `chapter ${p.chapter + 1}`}`;
    const c = chapters.get(key) ?? { title: key, q: 0, f: 0 };
    c.q += p.quizzes;
    c.f += p.first_try;
    chapters.set(key, c);
  }
  const strong = [...chapters.values()].filter((c) => c.q >= 6).sort((a, b) => b.f / b.q - a.f / a.q)[0];
  if (strong)
    facts.push([Target, `Your surest chapter so far is ${strong.title}: ${pct(strong.f, strong.q)}% right on the first try.`]);
  if (depth[2] >= 3) facts.push([Mountain, `${depth[2]} of your completed concepts are Advanced ones.`]);

  return (
    <section className="stats">
      <h1>Your stats</h1>
      <p className="muted">What you have read and what you have shown you understand. Nothing to keep up with.</p>

      <div className="stats-hero">
        <div className="hero-card">
          <h2>Concepts</h2>
          <div className="hero-body">
            <Ring parts={coverage} size={148} stroke={12} label={`${completed} of ${about}${total} concepts completed`}>
              <strong>{completed}</strong>
              <span className="muted">{total ? `of ${about}${total}` : "completed"}</span>
            </Ring>
            <Legend parts={coverage} />
          </div>
        </div>
        <div className="hero-card">
          <h2>Right on the first try</h2>
          <div className="hero-body">
            <Waffle
              share={quizzes ? firstTry / quizzes : 0}
              label={quizzes ? `${firstTry} of ${quizzes} quiz questions right on the first try` : "No quiz answers yet"}
            />
            <div className="hero-figure">
              <strong>{quizzes ? `${pct(firstTry, quizzes)}%` : "None yet"}</strong>
              <span className="muted">
                {quizzes
                  ? `${firstTry} of ${quizzes} questions, in completed concepts. Each square is 1%.`
                  : "Pass a concept's quiz and your answers fill this in."}
              </span>
            </div>
          </div>
        </div>
      </div>

      <div className="stat-tiles">
        <Tile icon={RotateCcw} value={d.due} label="Due for review" sub="Questions you missed, coming back" />
        <Tile icon={MessageCircleQuestion} value={questions} label="Questions asked" sub="In Ask the book" />
        <Tile icon={NotebookPen} value={notes} label="Notes" sub="On lessons" />
      </div>

      {completed > 0 && (
        <section className="stats-block">
          <h2>Depth of what you completed</h2>
          <Columns
            items={[
              { label: "Foundational", value: depth[0], tone: "dim" },
              { label: "Intermediate", value: depth[1], tone: "gold" },
              { label: "Advanced", value: depth[2], tone: "good" },
            ]}
          />
        </section>
      )}

      <section className="stats-block">
        <h2>By book</h2>
        {d.books.filter((b) => b.started || b.passed > 0).length === 0 && (
          <p className="muted">Start a book and it shows up here.</p>
        )}
        {d.books
          .filter((b) => b.started || b.passed > 0)
          .map((b) => {
            const done = d.progress.get(b.id)?.done.length ?? 0;
            const ps = d.galaxy.books.find((g) => g.id === b.id)?.planets ?? [];
            const q = ps.reduce((n, p) => n + p.quizzes, 0);
            const f = ps.reduce((n, p) => n + p.first_try, 0);
            return (
              <button key={b.id} className="stats-book" onClick={() => onBook(b.id, b.title)}>
                <span className="stats-book-title">
                  <strong>{b.title}</strong>
                  <span className="muted">
                    {b.passed} completed
                    {done > b.passed ? `, ${done - b.passed} read` : ""}
                    {b.concepts ? ` of ${b.estimated ? "about " : ""}${b.concepts}` : ""}
                    {q ? ` · ${pct(f, q)}% first try` : ""}
                  </span>
                </span>
                <Ring
                  size={44}
                  stroke={5}
                  label={b.title}
                  parts={[
                    { value: b.passed, tone: "good", label: "Completed" },
                    {
                      value: Math.max(0, done - b.passed),
                      tone: "gold",
                      label: "Read",
                    },
                    {
                      value: Math.max(0, b.concepts - Math.max(done, b.passed)),
                      tone: "faint",
                      label: "Not started",
                    },
                  ]}
                >
                  <BookOpen size={14} className="muted" />
                </Ring>
                <ArrowRight size={14} className="muted" />
              </button>
            );
          })}
      </section>

      <Comparison view={d.evaluation} />

      {facts.length > 0 && (
        <section className="stats-block">
          <h2>Worth knowing</h2>
          <ul className="facts icon-facts">
            {facts.map(([Icon, f]) => (
              <li key={f}>
                <Icon size={16} aria-hidden /> <span>{f}</span>
              </li>
            ))}
          </ul>
        </section>
      )}
    </section>
  );
}

function Tile({ icon: Icon, value, label, sub }: { icon: LucideIcon; value: number | string; label: string; sub: string }) {
  return (
    <div className="stat-tile">
      <Icon size={18} className="tile-icon" aria-hidden />
      <strong>{value}</strong>
      <span>{label}</span>
      <span className="muted">{sub}</span>
    </div>
  );
}

/** M05: adaptive vs standard lessons, scored on checks written from the book. */
function Comparison({ view }: { view: EvaluationView }) {
  const { adaptive, standard, verdict } = view.evaluation;
  if (!view.on && adaptive.concepts + standard.concepts === 0) return null;
  const share = (x: number | null) => (x === null ? "No checks yet" : `${Math.round(x * 100)}% of rubric points`);
  const row = (name: string, a: typeof adaptive) => (
    <tr>
      <th scope="row">{name}</th>
      <td>{a.concepts}</td>
      <td>{a.read}</td>
      <td>
        {a.checked} · {share(a.check_share)}
      </td>
      <td>{a.reviews[1] ? `${a.reviews[0]} of ${a.reviews[1]}` : "None yet"}</td>
    </tr>
  );
  return (
    <section className="stats-block">
      <h2>Adaptive vs standard lessons</h2>
      <p className="muted small">
        {view.on ? "Comparing is on." : "Comparing is off; earlier results are kept."} The checks are written from the book, not
        from either lesson, so both kinds are scored the same way. Review answers come from each lesson's own quizzes, so they are
        a weaker signal.
      </p>
      <Bars
        rows={[
          {
            label: "Adaptive",
            share: adaptive.check_share,
            note: share(adaptive.check_share),
            tone: "gold",
          },
          {
            label: "Standard",
            share: standard.check_share,
            note: share(standard.check_share),
            tone: "dim",
          },
        ]}
      />
      <details className="as-table">
        <summary>Show as a table</summary>
        <table className="compare-table">
          <thead>
            <tr>
              <th scope="col">Lesson</th>
              <th scope="col">Concepts</th>
              <th scope="col">Read</th>
              <th scope="col">Checked · score</th>
              <th scope="col">Reviews right</th>
            </tr>
          </thead>
          <tbody>
            {row("Adaptive", adaptive)}
            {row("Standard", standard)}
          </tbody>
        </table>
      </details>
      <p>{verdict}</p>
    </section>
  );
}
