import Help from "./Help";
import Start from "./Start";
import { useEffect, useState } from "react";
import { api, type BookCard, type EvaluationView, type Galaxy, type Progress } from "./api";
import { Cover } from "./App";
import { Bars, Columns, Legend, Stack, Waffle, type Part } from "./Charts";
import { count } from "./Copy";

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

export function Stats({ onLibrary, onBook, fail }: { onLibrary: () => void; onBook: (id: string, title: string) => void; fail: (e: unknown) => void }) {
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
    { value: explored, tone: "dim", label: "Read, quiz open" },
    {
      value: Math.max(0, total - completed - explored),
      tone: "faint",
      label: "Not started",
    },
  ];

  // A few plain facts, only when there is enough behind them.
  const facts: string[] = [];
  if (d.due) facts.push(`${count(d.due, "question")} you missed ${d.due === 1 ? "is" : "are"} due for review.`);
  else if (completed) facts.push("Nothing is due for review.");
  if (questions || notes)
    facts.push(`In the concepts you completed, you asked ${count(questions, "question")} and wrote ${count(notes, "note")}.`);
  const degree = new Map<string, number>();
  for (const l of d.galaxy.links) for (const id of [l.from, l.to]) degree.set(id, (degree.get(id) ?? 0) + 1);
  const hub = planets.reduce<(typeof planets)[number] | null>(
    (best, p) => ((degree.get(p.id) ?? 0) > (best ? (degree.get(best.id) ?? 0) : 0) ? p : best),
    null,
  );
  if (hub && (degree.get(hub.id) ?? 0) >= 3)
    facts.push(
      `"${hub.title}" (${hub.book}) connects to ${degree.get(hub.id)} other ideas, more than any other concept you have completed.`,
    );
  const asked = planets.reduce<(typeof planets)[number] | null>(
    (best, p) => (p.questions > (best?.questions ?? 0) ? p : best),
    null,
  );
  if (asked && asked.questions >= 2)
    facts.push(`You asked the most about "${asked.title}": ${asked.questions} questions.`);
  const chapters = new Map<string, { title: string; q: number; f: number }>();
  for (const p of planets) {
    const key = `${p.chapter_title || `chapter ${p.chapter + 1}`} in ${p.book}`;
    const c = chapters.get(key) ?? { title: key, q: 0, f: 0 };
    c.q += p.quizzes;
    c.f += p.first_try;
    chapters.set(key, c);
  }
  const strong = [...chapters.values()].filter((c) => c.q >= 6).sort((a, b) => b.f / b.q - a.f / a.q)[0];
  if (strong)
    facts.push(`Your surest chapter so far is ${strong.title}: ${pct(strong.f, strong.q)}% right on the first try.`);
  if (depth[2] >= 3) facts.push(`${depth[2]} of your completed concepts are Advanced ones.`);

  const reading = d.books.filter((b) => b.started || b.passed > 0);
  const longest = Math.max(1, ...reading.map((b) => Math.max(b.concepts, b.passed, d.progress.get(b.id)?.done.length ?? 0)));

  return (
    <div className="page stats-page">
      <div className="hero">
        <h1>Your stats <Help of="stats" /></h1>
        <p>What you have read and what you have shown you understand. Nothing to keep up with.</p>
      </div>

      <section>
        <p className="amount">
          {total ? `${completed} of ${about}${count(total, "concept")} completed` : "No concepts completed yet"}
        </p>
        {total > 0 && <Stack parts={coverage} label={`${completed} of ${about}${total} concepts completed`} />}
        <Legend parts={coverage} />
      </section>

      <section>
        <h2 className="shelf-name">By book</h2>
        {reading.length === 0 && <Start title="No reading yet" then="Read a lesson, and your progress shows up here" onLibrary={onLibrary} />}
        {reading.map((b) => {
          const done = d.progress.get(b.id)?.done.length ?? 0;
          const ps = d.galaxy.books.find((g) => g.id === b.id)?.planets ?? [];
          const q = ps.reduce((n, p) => n + p.quizzes, 0);
          const f = ps.reduce((n, p) => n + p.first_try, 0);
          const all = Math.max(b.concepts, done, b.passed);
          return (
            <button key={b.id} className="stats-book" onClick={() => onBook(b.id, b.title)}>
              <span aria-hidden>
                <Cover bookId={b.id} title={b.title} />
              </span>
              <span className="stats-book-title">
                <strong>{b.title}</strong>
                <Stack
                  share={all / longest}
                  parts={[
                    { value: b.passed, tone: "good", label: "Completed" },
                    { value: Math.max(0, done - b.passed), tone: "dim", label: "Read, quiz open" },
                    { value: Math.max(0, all - Math.max(done, b.passed)), tone: "faint", label: "Not started" },
                  ]}
                />
                <span className="muted">
                  {b.passed} completed
                  {done > b.passed ? `, ${done - b.passed} read` : ""}
                  {b.concepts ? ` of ${b.estimated ? "about " : ""}${b.concepts}` : ""}
                  {q ? `. ${pct(f, q)}% right on the first try` : ""}
                </span>
              </span>
            </button>
          );
        })}
      </section>

      <div className="stats-pair">
        <section>
          <h2 className="shelf-name">Right on the first try</h2>
          <div className="hero-body">
            <Waffle
              share={quizzes ? firstTry / quizzes : 0}
              label={quizzes ? `${firstTry} of ${quizzes} quiz questions right on the first try` : "No quiz answers yet"}
            />
            <div>
              <p className="amount">{quizzes ? `${pct(firstTry, quizzes)}%` : "None yet"}</p>
              <p className="muted">
                {quizzes
                  ? `${firstTry} of ${quizzes} questions, in completed concepts. Each square is 1%.`
                  : "Pass a concept's quiz and your answers fill this in."}
              </p>
            </div>
          </div>
        </section>
        {completed > 0 && (
          <section>
            <h2 className="shelf-name">Depth of what you completed</h2>
            <Columns
              items={["Foundational", "Intermediate", "Advanced"].map((label, i) => ({ label, value: depth[i], tone: "chart" as const }))}
            />
          </section>
        )}
      </div>

      <Comparison view={d.evaluation} />

      {facts.length > 0 && (
        <section>
          <h2 className="shelf-name">Worth knowing</h2>
          <ul className="facts">
            {facts.map((f) => (
              <li key={f}>{f}</li>
            ))}
          </ul>
        </section>
      )}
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
        {a.checked}: {share(a.check_share)}
      </td>
      <td>{a.reviews[1] ? `${a.reviews[0]} of ${a.reviews[1]}` : "None yet"}</td>
    </tr>
  );
  return (
    <section>
      <h2 className="shelf-name">Adaptive vs standard lessons</h2>
      <p className="muted lead">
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
            tone: "chart",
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
              <th scope="col">Checked, with score</th>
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
