// D04: find a paper on arXiv (cosmic shell), and read it as a piece of research
// (inside the paper, in its own colours).
import { BookOpen, Download, RefreshCw, Search } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { api, type FoundPaper, type PaperClaim, type PaperReport, type PaperStatus, type PaperView } from "./api";
import { Thinking } from "./App";
import { OutsideGate, PageLink } from "./Outside";

const absUrl = (id: string) => `https://arxiv.org/abs/${id}`;
const people = (names: string[]) => (names.length > 4 ? `${names.slice(0, 3).join(", ")} and ${names.length - 3} more` : names.join(", "));

function StatusBadge({ status }: { status: PaperStatus }) {
  return (
    <span className={`badge ${status.published ? "good" : "warn"}`} title={status.text}>
      {status.published ? "Published" : "Preprint"}
    </span>
  );
}

export function FindPapers({ onOpen, fail }: { onOpen: (bookId: string, title: string) => void; fail: (e: unknown) => void }) {
  const [words, setWords] = useState("");
  const [found, setFound] = useState<FoundPaper[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [adding, setAdding] = useState<string | null>(null);

  const search = async () => {
    setBusy(true);
    try {
      setFound(await api.findPapers(words));
    } catch (e) {
      fail(e);
    }
    setBusy(false);
  };
  const add = async (f: FoundPaper) => {
    setAdding(f.paper.title);
    try {
      onOpen(await api.importPaper(f.paper.id), f.paper.title);
    } catch (e) {
      fail(e);
      setAdding(null);
    }
  };
  if (adding) return <Thinking title="Adding the paper" tip={`Downloading "${adding}" from arXiv and finding its sections.`} />;
  return (
    <div className="page papers">
      <div className="hero">
        <h1>Find a paper</h1>
        <p>Search arXiv by topic, or paste a paper's number or link.</p>
      </div>
      <OutsideGate service="arxiv" fail={fail}>
        <form
          className="paper-search"
          onSubmit={(e) => {
            e.preventDefault();
            search();
          }}
        >
          <input value={words} onChange={(e) => setWords(e.target.value)} aria-label="Topic, arXiv number or link" placeholder="spaced repetition, or 1602.07032" />
          <button className="btn primary" disabled={busy || !words.trim()}>
            <Search size={14} /> {busy ? "Searching" : "Search arXiv"}
          </button>
        </form>
        <div aria-live="polite">
          {found?.length === 0 && <p className="muted">arXiv has no paper for these words. Try fewer or broader ones.</p>}
          {found?.map((f) => (
            <article className="card paper-hit" key={f.paper.id}>
              <h3>{f.paper.title}</h3>
              <p className="muted small">
                {people(f.paper.authors)}, {f.paper.published.slice(0, 4)}
              </p>
              <p className="paper-tags">
                <StatusBadge status={f.status} /> <span className="muted small">{f.status.text}</span>
              </p>
              <details>
                <summary>Abstract</summary>
                <p>{f.paper.summary}</p>
              </details>
              <div className="row">
                {f.book_id ? (
                  <button className="btn" onClick={() => onOpen(f.book_id!, f.paper.title)}>
                    <BookOpen size={13} /> Open, it is in your library
                  </button>
                ) : (
                  <button className="btn primary" onClick={() => add(f)}>
                    <Download size={13} /> Add to library
                  </button>
                )}
                <PageLink url={absUrl(f.paper.id)} fail={fail}>
                  arXiv {f.paper.id}
                </PageLink>
              </div>
            </article>
          ))}
        </div>
        <p className="muted small">Thank you to arXiv for use of its open access interoperability.</p>
      </OutsideGate>
    </div>
  );
}

const PARTS: [keyof Omit<PaperReport, "dropped" | "checked">, string, string][] = [
  ["question", "Question", "The AI found no stated question with a passage to back it."],
  ["hypotheses", "Hypotheses", "The AI found no stated hypothesis with a passage to back it."],
  ["methods", "Methods", "The AI found no method with a passage to back it."],
  ["results", "Results", "The AI found no result with a passage to back it."],
  ["limitations", "Limitations", "The AI found no stated limitation with a passage to back it. That does not mean there are none."],
];

export function Research({
  bookId,
  onSource,
  fail,
}: {
  bookId: string;
  /** Open the paper at a page with the passage marked. */
  onSource: (page: number, find: string) => void;
  fail: (e: unknown) => void;
}) {
  const [view, setView] = useState<PaperView | null>(null);
  const [busy, setBusy] = useState(false);
  const load = useCallback(() => api.paper(bookId).then(setView, fail), [bookId, fail]);
  useEffect(() => {
    load();
  }, [load]);
  const read = async () => {
    setBusy(true);
    try {
      await api.readPaper(bookId);
      await load();
    } catch (e) {
      fail(e);
    }
    setBusy(false);
  };
  if (busy) return <Thinking title="Reading the paper" tip="The AI looks for the question, methods, results and limitations. Each claim needs a quote from the paper. Then it checks the claims, and reads again if a part is missing, so this can take minutes." />;
  if (!view) return null;
  const { paper: p, status, report } = view;
  const claim = (c: PaperClaim, i: number) => (
    <li key={i}>
      <p>{c.text}</p>
      <blockquote>{c.evidence.text}</blockquote>
      {c.evidence.page != null && (
        <button className="badge link" onClick={() => onSource(c.evidence.page!, c.evidence.text)}>
          <BookOpen size={11} /> Page {c.evidence.page}
        </button>
      )}
    </li>
  );
  return (
    <div className="page research">
      <header className="hero">
        <h1>{p.title}</h1>
        <p>{p.authors.join(", ")}</p>
        <p className="paper-tags">
          <StatusBadge status={status} /> <span>{status.text}</span>
        </p>
        {p.comment && <p className="muted small">The authors' note on arXiv: "{p.comment}"</p>}
      </header>
      <section className="card">
        <h2>Where it came from</h2>
        <dl className="paper-facts">
          <dt>Source</dt>
          <dd>
            <PageLink url={absUrl(p.id)} fail={fail}>
              arXiv {p.id}
            </PageLink>{" "}
            version {p.version}, {p.category}
          </dd>
          <dt>First posted</dt>
          <dd>{p.published}</dd>
          <dt>This version</dt>
          <dd>{p.updated}</dd>
          <dt>Added here</dt>
          <dd>{view.imported_at.slice(0, 10)}</dd>
        </dl>
      </section>
      {report ? (
        <>
          <p className="muted small">
            Written by the AI from the paper. Each claim has a quote found in the text
            {report.checked ? ", and a second pass dropped claims the passage around it did not back. It can still be wrong, so check the ones you rely on." : ", but check that the quote says what the claim says."}
            {report.dropped > 0 && ` ${report.dropped} ${report.dropped === 1 ? "claim was" : "claims were"} left out because no passage backs them.`}
            {view.skipped.length > 0 && ` This is a long paper: ${view.skipped.length === 1 ? `page ${view.skipped[0]} was` : `pages ${view.skipped[0]} to ${view.skipped[view.skipped.length - 1]} were`} not read for this.`}
          </p>
          {PARTS.map(([key, name, none]) => (
            <section className="card paper-part" key={key}>
              <h2>{name}</h2>
              {report[key].length ? <ul>{report[key].map(claim)}</ul> : <p className="muted">{none}</p>}
            </section>
          ))}
          <button className="btn ghost" onClick={read}>
            <RefreshCw size={13} /> Read the paper again
          </button>
        </>
      ) : (
        <section className="card">
          <h2>What the paper says</h2>
          <p>Your AI reads the paper and lists its question, hypotheses, methods, results and limitations, each with a quote and page.</p>
          <button className="btn primary" onClick={read}>
            Read the paper
          </button>
        </section>
      )}
      <section className="card">
        <h2>References</h2>
        {view.references.length ? (
          <details>
            <summary>{view.references.length} entries, as printed in the paper</summary>
            <ol className="paper-refs">
              {view.references.map((r, i) => (
                <li key={i}>
                  {r.text}{" "}
                  {r.arxiv && (
                    <PageLink url={absUrl(r.arxiv)} fail={fail}>
                      arXiv {r.arxiv}
                    </PageLink>
                  )}
                </li>
              ))}
            </ol>
          </details>
        ) : (
          <p className="muted">No reference list was found in the text of this paper.</p>
        )}
      </section>
    </div>
  );
}
