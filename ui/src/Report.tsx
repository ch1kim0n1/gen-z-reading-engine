// Settings, Test and report (ADR 0021): the test path of the invited alpha,
// and a problem report the learner reads, changes and saves as a file.
// The app sends neither.
import { useEffect, useRef, useState } from "react";
import { Check } from "lucide-react";
import { api, errorText, type TesterPath, type TesterStats } from "./api";
import { Bars, Columns, Waffle } from "./Charts";
import { COMPUTER, OS } from "./os";

let opened = false;
/** Counts the window opening once, then each minute it is in front while the
 * learner does something (alpha stats, kept on this computer). */
/** The study chapter whose text, summary or lesson is on screen (ADR 0022). */
export const studyOnScreen: { page: number | null; lesson: number | null } = { page: null, lesson: null };

export function useTesterClock() {
  useEffect(() => {
    if (!opened) api.note("session");
    opened = true;
    let last = Date.now();
    const seen = () => (last = Date.now());
    const kinds = ["pointerdown", "keydown", "wheel", "scroll"] as const;
    for (const k of kinds) window.addEventListener(k, seen, { capture: true, passive: true });
    const tick = setInterval(() => {
      if (document.visibilityState !== "visible" || !document.hasFocus() || Date.now() - last >= 120_000) return;
      api.note("minute");
      const chapter = studyOnScreen.page ?? studyOnScreen.lesson;
      if (chapter !== null) api.studyMinute(chapter).catch(() => {});
    }, 60_000);
    return () => {
      clearInterval(tick);
      for (const k of kinds) window.removeEventListener(k, seen, { capture: true });
    };
  }, []);
}

/** A YYYY-MM-DD date the app kept, read as a day here, not as midnight UTC. */
const day = (at: string) => new Date(`${at}T00:00`).toLocaleDateString(undefined, { dateStyle: "medium" });

export function ReportSettings({ onStudy }: { onStudy: () => void }) {
  const [path, setPath] = useState<TesterPath | null>(null);
  const [told, setTold] = useState("");
  const [report, setReport] = useState<string | null>(null);
  const [status, setStatus] = useState("");
  const [busy, setBusy] = useState(false);
  const draft = useRef<HTMLTextAreaElement>(null);
  const form = useRef<HTMLTextAreaElement>(null);
  const was = useRef(false);
  useEffect(() => void api.testerPath().then(setPath, (e) => setStatus(errorText(e))), []);
  // The report replaces the form: focus moves to it, so a screen reader reads it.
  const showing = report !== null;
  useEffect(() => {
    if (showing) draft.current?.focus();
    else if (was.current) form.current?.focus();
    was.current = showing;
  }, [showing]);

  const prepare = () =>
    api.problemReport(told).then(
      (text) => (setReport(text), setStatus("")),
      (e) => setStatus(errorText(e)),
    );
  const save = async () => {
    if (report === null) return;
    setBusy(true);
    try {
      const where = await api.saveProblemReport(report);
      setStatus(where ? `Saved to ${where}. Send this file to the person who invited you.` : "");
    } catch (e) {
      setStatus(errorText(e));
    } finally {
      setBusy(false);
    }
  };

  const done = path?.steps.filter((s) => s.done).length ?? 0;
  return (
    <>
      <h3>Test and report</h3>
      {path?.testing && (
        <section className="setting">
          <h4>Test path</h4>
          <p className="muted">
            The steps to try once in this test version, {done} of {path.steps.length} done. The app notes the day each was first done, on
            this computer only.
          </p>
          <ol className="tester-path">
            {path.steps.map((s) => (
              <li key={s.step} className={s.done ? "done" : ""}>
                <span className="tester-mark" aria-hidden="true">
                  {s.done && <Check size={14} />}
                </span>
                <span>{s.label}</span>
                <span className="muted">{s.done ? day(s.done) : "Not yet"}</span>
              </li>
            ))}
          </ol>
        </section>
      )}
      {path?.testing && (
        <section className="setting">
          <h4>Learning study</h4>
          <p className="muted">
            Three chapters of a short book, each learnt a different way, with questions before, right after and seven days later. It helps
            show whether the app's lessons teach better than reading. Your answers stay on this {COMPUTER}.
          </p>
          <div className="row">
            <button className="btn" onClick={onStudy}>
              Open the study
            </button>
          </div>
        </section>
      )}
      {path?.testing && <StatsSection />}

      <section className="setting">
        <h4>Report a problem</h4>
        <p className="muted">
          The app sends nothing. It writes a text file where you choose, and you send the file yourself. You can read and change all of it
          before saving.
        </p>
        {report === null ? (
          <>
            <label className="field">
              <span>What happened</span>
              <textarea ref={form} rows={5} maxLength={20000} value={told} onChange={(e) => setTold(e.target.value)} placeholder="What you did, what you expected and what the app did instead." />
            </label>
            <p className="muted">
              The report adds the app and {OS} version, the kind of processor, which versions you hear of, whether the AI runs on this
              computer or in the cloud, how many books and lessons you have, your test path, the stats above, and where and when the app showed its last twenty
              errors in this window. Not the words of those errors, book text, notes, keys or addresses. If you took part in the learning
              study, the report also includes your study answers, written answers and active minutes. If an error message helps, copy it into
              what you write.
            </p>
            <div className="row">
              <button className="btn" onClick={prepare}>
                Prepare report
              </button>
            </div>
          </>
        ) : (
          <>
            <label className="field">
              <span>The report, as it will be saved</span>
              <textarea ref={draft} className="report-text" rows={16} value={report} onChange={(e) => setReport(e.target.value)} spellCheck={false} />
            </label>
            <div className="row">
              <button className="btn" onClick={() => (setReport(null), setStatus(""))}>
                Back
              </button>
              <button className="btn primary" disabled={busy} onClick={save}>
                Save report
              </button>
            </div>
          </>
        )}
        <p className="hint" role="status">
          {status}
        </p>
      </section>
    </>
  );
}

const minutes = (m: number) => (m < 60 ? `${m} min` : `${Math.floor(m / 60)} h ${m % 60} min`);

/** Alpha stats: plain counts of what the tester did, and how the AI ran. No scores or streaks (UX19). */
function StatsSection() {
  const [s, setS] = useState<TesterStats | null>(null);
  useEffect(() => void api.testerStats().then(setS, () => {}), []);
  if (!s) return null;
  const t = s.total;
  const answered = t.right + t.wrong;
  const recent = s.days.slice(-14);
  const reached = s.journey.filter((j) => j.minutes !== null);
  const longest = Math.max(1, ...reached.map((j) => j.minutes ?? 0));
  const counts: [string, number][] = [
    ["Days used", s.days.length],
    ["Sessions", t.sessions],
    ["Active time", t.minutes],
    ["Lessons opened", t.lessons],
    ["Read to the end", t.finished],
    ["Citations opened", t.citations],
    ["Questions asked", t.questions],
  ];
  return (
    <section className="setting tester-stats">
      <h4>Your test in numbers</h4>
      <p className="muted">Counted on this computer while you test. They go into a report only when you save one.</p>
      <dl className="tester-counts">
        {counts.map(([label, n]) => (
          <div key={label}>
            <dt className="muted">{label}</dt>
            <dd>{label === "Active time" ? minutes(n) : n}</dd>
          </div>
        ))}
      </dl>

      {recent.some(([, day]) => day.minutes > 0) && (
        <>
          <h5>Active minutes by day</h5>
          <Columns height={72} items={recent.map(([d, day]) => ({ label: d.slice(5), value: day.minutes, tone: "chart" as const }))} />
        </>
      )}

      {reached.length > 0 && (
        <>
          <h5>Time from the first start</h5>
          <Bars
            rows={s.journey.map((j) => ({
              label: j.label,
              share: j.minutes === null ? null : Math.max(0.01, j.minutes / longest),
              note: j.minutes === null ? "Not yet" : minutes(j.minutes),
              tone: "chart" as const,
            }))}
          />
        </>
      )}

      {answered > 0 && (
        <>
          <h5>Quiz answers on the first try</h5>
          <div className="hero-body">
            <Waffle share={t.right / answered} label={`${t.right} of ${answered} right on the first try`} />
            <p className="muted">
              {t.right} right, {t.wrong} wrong. Each square is 1%.
            </p>
          </div>
        </>
      )}

      <p className="muted">
        {COMPUTER}: {s.hardware.chip}, {s.hardware.memory_gb.toFixed(1)} GB memory.
        {s.first_lesson_seconds !== null && ` First lesson after a book: ${s.first_lesson_seconds} s.`}
        {s.peak_memory_mb !== null && ` Peak engine memory: ${(s.peak_memory_mb / 1024).toFixed(1)} GB.`}
        {s.library_bytes !== null && ` Library on disk: ${(s.library_bytes / 1_048_576).toFixed(1)} MB.`}
      </p>

      <h5>AI</h5>
      {s.ai.length === 0 ? (
        <p className="muted">Nothing built yet.</p>
      ) : (
        <table className="tester-ai">
          <thead>
            <tr>
              <th scope="col">Work</th>
              <th scope="col">Model</th>
              <th scope="col">Runs</th>
              <th scope="col">Failed</th>
              <th scope="col">p50</th>
              <th scope="col">p95</th>
              <th scope="col">Cost</th>
              <th scope="col">Tokens a second</th>
              <th scope="col">Memory</th>
            </tr>
          </thead>
          <tbody>
            {s.ai.map((a) => (
              <tr key={`${a.task}/${a.model}/${a.local}`}>
                <td>{a.label}</td>
                <td>{a.local ? `${a.model}, on this computer` : a.model}</td>
                <td>{a.runs}</td>
                <td>{a.failed}</td>
                <td>{a.seconds.toFixed(1)} s</td>
                <td>{a.p95_seconds.toFixed(1)} s</td>
                <td>${(a.cost_microusd / 1_000_000).toFixed(4)}</td>
                <td>{a.tokens_per_second === null ? "Not known" : a.tokens_per_second.toFixed(1)}</td>
                <td>{a.memory_mb === null ? "Not known" : `${(a.memory_mb / 1024).toFixed(1)} GB`}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </section>
  );
}
