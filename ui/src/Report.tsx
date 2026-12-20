// Settings, Test and report (ADR 0021): the test path of the invited alpha,
// and a problem report the learner reads, changes and saves as a file.
// The app sends neither.
import { useEffect, useRef, useState } from "react";
import { Check } from "lucide-react";
import { api, errorText, type TesterPath } from "./api";

/** A YYYY-MM-DD date the app kept, read as a day here, not as midnight UTC. */
const day = (at: string) => new Date(`${at}T00:00`).toLocaleDateString(undefined, { dateStyle: "medium" });

export function ReportSettings() {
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
              The report adds the app and macOS version, the kind of processor, which versions you hear of, whether the AI runs on this
              computer or in the cloud, how many books and lessons you have, your test path, and where and when the app showed its last twenty
              errors in this window. Not the words of those errors, book text, notes, keys or addresses. If an error message helps, copy it
              into what you write.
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
