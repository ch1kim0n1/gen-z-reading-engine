// The alpha study (ADR 0022): three chapters, each learnt one way, with
// questions before, right after and seven days later. Test versions only.
// Answers stay on this computer.
import { useCallback, useEffect, useState } from "react";
import { studyOnScreen } from "./Report";
import { api, errorText, type StudyAnswer, type StudyCondition, type StudyQuestion, type StudyRun, type StudyView } from "./api";
import { COMPUTER } from "./os";

const WAYS: Record<StudyCondition, string> = {
  reading: "Read the chapter",
  summary: "Read a summary",
  lesson: "Take the app's lesson",
};

/** A YYYY-MM-DD date read as the learner's own day. */
const day = (at: string) => new Date(`${at}T00:00`).toLocaleDateString(undefined, { weekday: "long", month: "long", day: "numeric" });

type OnLesson = (bookId: string, chapter: number, index: number) => void;

export function StudyPage({
  onLesson,
  onLearning,
  onEnd,
}: {
  onLesson: OnLesson;
  /** The chapter being learnt through lessons, found again after a restart. */
  onLearning: (bookId: string, index: number | null) => void;
  onEnd: () => void;
}) {
  const [v, setV] = useState<StudyView | null>(null);
  const [status, setStatus] = useState("");
  const [busy, setBusy] = useState(false);
  const load = useCallback(() => api.study().then(setV, (e) => setStatus(errorText(e))), []);
  useEffect(() => void load(), [load]);
  useEffect(() => {
    if (!v?.book_id) return;
    const i = v.runs.findIndex((r) => r.phase === "studying" && r.condition === "lesson");
    onLearning(v.book_id, i < 0 ? null : i);
  }, [v, onLearning]);
  const run = (p: () => Promise<unknown>) => {
    if (busy) return;
    setBusy(true);
    p()
      .then(() => (setStatus(""), load()), (e) => setStatus(errorText(e)))
      .finally(() => setBusy(false));
  };

  if (!v) return <div className="page" role="status">{status}</div>;
  return (
    <div className="page study">
      <div className="hero">
        <h1>Learning study</h1>
        <p className="muted">
          Three chapters of The Art of War, one a day or further apart, each learnt a different way. Questions come before, right after,
          and again seven days later.
        </p>
      </div>
      {!v.testing ? (
        <p>The study runs only on test versions of the app.</p>
      ) : v.tester === null ? (
        <Consent busy={busy} onStart={(n) => run(() => api.studyStart(n))} />
      ) : (
        <>
          <ol className="study-runs">
            {v.runs.map((r, i) => (
              <Chapter key={r.chapter} run={r} index={i} bookId={v.book_id!} onLesson={onLesson} onEnd={onEnd} act={run} busy={busy} />
            ))}
          </ol>
          {v.preference && <Preference busy={busy} prompt={v.preference} onSave={(t) => run(() => api.studyPreference(t))} />}
          {v.preference_given && <p className="muted">Thank you. That was the last question of the study.</p>}
        </>
      )}
      <p className="hint" role="status">
        {status}
      </p>
    </div>
  );
}

function Consent({ onStart, busy }: { onStart: (tester: number) => void; busy: boolean }) {
  const [n, setN] = useState("");
  const [agreed, setAgreed] = useState(false);
  const tester = Number.parseInt(n, 10);
  return (
    <section className="setting study-consent">
      <h2>Before you start</h2>
      <ul>
        <li>You learn three chapters, at most one a day. Each takes about 10 to 20 minutes, plus a few questions before and after.</li>
        <li>Seven days after each chapter, the app asks a few more questions. You have four days to answer them.</li>
        <li>Your answers and minutes stay on this {COMPUTER}.</li>
        <li>The person who invited you reads your written answers without knowing which way you learnt each chapter.</li>
        <li>You can stop at any time. Nothing is sent.</li>
      </ul>
      <label className="field">
        <span>Your tester number, from the person who invited you</span>
        <input inputMode="numeric" value={n} onChange={(e) => setN(e.target.value.replace(/\D/g, "").slice(0, 2))} />
      </label>
      <label className="check">
        <input type="checkbox" checked={agreed} onChange={(e) => setAgreed(e.target.checked)} />
        <span>I agree to take part</span>
      </label>
      <div className="row">
        <button className="btn primary" disabled={busy || !agreed || !(tester > 0)} onClick={() => onStart(tester)}>
          Start the study
        </button>
      </div>
    </section>
  );
}

function Chapter({
  run: r,
  index,
  bookId,
  onLesson,
  onEnd,
  act,
  busy,
}: {
  run: StudyRun;
  index: number;
  bookId: string;
  onLesson: OnLesson;
  onEnd: () => void;
  act: (p: () => Promise<unknown>) => void;
  busy: boolean;
}) {
  const head = (
    <h2>
      Chapter {r.chapter}: {r.title}
      <small className="muted study-way">{WAYS[r.condition]}</small>
    </h2>
  );
  const answer = (a: StudyAnswer[]) => act(() => api.studyAnswer(index, a));
  let body;
  switch (r.phase) {
    case "locked":
      body = <p className="muted">{r.opens ? `Opens on ${day(r.opens)}.` : "Opens the day after the chapter before it."}</p>;
      break;
    case "before":
      body = (
        <Questions
          intro="First, a few questions on what you know already. Guess if you are not sure; nobody expects you to know."
          questions={r.questions}
          onSave={answer}
          busy={busy}
        />
      );
      break;
    case "studying":
      body = (
        <>
          {r.condition !== "lesson" && <OnScreen index={index} />}
          {r.condition === "reading" && <ChapterText index={index} />}
          {r.condition === "summary" && (
            <div className="study-reading">
              {r.summary.map((p, i) => (
                <p key={i}>{p}</p>
              ))}
            </div>
          )}
          {r.condition === "lesson" && (
            <>
              <p>Learn this chapter with the app's lessons. Open the chapter, let the app map it, and go through its lessons.</p>
              <div className="row">
                <button className="btn" disabled={r.book_chapter === null} onClick={() => onLesson(bookId, r.book_chapter!, index)}>
                  Open the chapter's lessons
                </button>
              </div>
            </>
          )}
          <p className="muted">
            When you have finished, press I'm done. The questions come next, without the chapter on screen. Please keep to this one way of
            learning for this chapter.
          </p>
          <div className="row">
            <button className="btn primary" disabled={busy} onClick={() => (onEnd(), act(() => api.studyDone(index)))}>
              I'm done
            </button>
          </div>
        </>
      );
      break;
    case "after":
      body = <Questions intro="Answer from memory, without looking back at the chapter." questions={r.questions} onSave={answer} busy={busy} />;
      break;
    case "waiting":
      body = <p className="muted">Done for now. The 7-day questions open on {day(r.opens)}.</p>;
      break;
    case "later":
      body = (
        <Questions
          intro={`Seven days on: answer from memory. These close at the end of ${day(r.until)}.`}
          questions={r.questions}
          onSave={answer}
          busy={busy}
        />
      );
      break;
    case "missed":
      body = <p className="muted">The 7-day questions for this chapter have closed.</p>;
      break;
    case "complete":
      body = (
        <p>
          Done. Choices right after: {r.scores![0][0]} of {r.scores![0][1]}. Seven days later: {r.scores![1][0]} of {r.scores![1][1]}.
          {r.minutes > 0 && ` You spent ${r.minutes} active minutes learning it.`}
        </p>
      );
      break;
  }
  const open = ["before", "studying", "after", "later"].includes(r.phase);
  return (
    <li className={`setting study-run${open ? " open" : ""}`}>
      {head}
      {body}
    </li>
  );
}

/** Marks this chapter's text or summary as on screen, for its minutes. */
function OnScreen({ index }: { index: number }) {
  useEffect(() => {
    studyOnScreen.page = index;
    return () => void (studyOnScreen.page = null);
  }, [index]);
  return null;
}

function ChapterText({ index }: { index: number }) {
  const [text, setText] = useState<string | null>(null);
  const [failed, setFailed] = useState("");
  useEffect(() => void api.studyText(index).then(setText, (e) => setFailed(errorText(e))), [index]);
  if (text === null) return <p role="status">{failed || "Opening the chapter…"}</p>;
  return (
    <div className="study-reading">
      {text
        // The translator's page numbers, as "[p. 32]", are not part of the reading.
        .replace(/\[p\. ?\d+\]\s*/g, "")
        .split(/\n+/)
        .map((p) => p.trim())
        // The page's heading repeats as the first line of its text.
        .filter((p, i, all) => p && p !== all[i - 1])
        .map((p, i) => (
          <p key={i}>{p}</p>
        ))}
    </div>
  );
}

function Questions({
  intro,
  questions,
  onSave,
  busy,
}: {
  intro: string;
  questions: StudyQuestion[];
  onSave: (a: StudyAnswer[]) => void;
  busy: boolean;
}) {
  const [a, setA] = useState<(StudyAnswer | null)[]>(() => questions.map((q) => (q.kind === "choice" ? null : "")));
  const set = (i: number, x: StudyAnswer) => setA((old) => old.map((y, j) => (j === i ? x : y)));
  const ready = !busy && a.every((x) => x !== null && (typeof x !== "string" || x.trim() !== ""));
  return (
    <form
      className="study-questions"
      onSubmit={(e) => {
        e.preventDefault();
        if (ready) onSave(a as StudyAnswer[]);
      }}
    >
      <p>{intro}</p>
      {questions.map((q, i) =>
        q.kind === "choice" ? (
          <fieldset key={i}>
            <legend>{q.prompt}</legend>
            {q.options.map((o, k) => (
              <label key={k} className="check">
                <input type="radio" name={`q${i}`} checked={a[i] === k} onChange={() => set(i, k)} />
                <span>{o}</span>
              </label>
            ))}
          </fieldset>
        ) : (
          <label key={i} className="field">
            <span>{q.prompt}</span>
            <textarea rows={4} maxLength={4000} value={a[i] as string} onChange={(e) => set(i, e.target.value)} />
          </label>
        ),
      )}
      <div className="row">
        <button className="btn primary" type="submit" disabled={!ready}>
          Save answers
        </button>
      </div>
    </form>
  );
}

function Preference({ prompt, onSave, busy }: { prompt: string; onSave: (text: string) => void; busy: boolean }) {
  const [t, setT] = useState("");
  return (
    <section className="setting">
      <label className="field">
        <span>{prompt}</span>
        <textarea rows={4} maxLength={4000} value={t} onChange={(e) => setT(e.target.value)} />
      </label>
      <div className="row">
        <button className="btn primary" disabled={busy || !t.trim()} onClick={() => onSave(t)}>
          Save
        </button>
      </div>
    </section>
  );
}
