// D05: books and papers for a topic the library doesn't cover. What the catalog
// says, what the AI judged and what the learner accepted stay apart.
import { Check, Download, Loader2, Search, Trash2 } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { api, type AcceptedSource, type SuggestedSource } from "./api";
import { OutsideGate, OutsidePicture, PageLink, useOutside } from "./Outside";

const CATALOG = { arxiv: "arXiv", open_library: "Open Library", youtube: "YouTube" };
type Topic = { topic: string; why: string };

function SourceCard({
  s,
  accepted,
  onAccept,
  onRemove,
  onAdd,
  adding,
  fail,
}: {
  s: SuggestedSource;
  accepted?: AcceptedSource;
  onAccept?: () => void;
  onRemove?: () => void;
  /** Add an arXiv paper to the library. */
  onAdd: (id: string, title: string) => void;
  /** The paper being downloaded, if any. */
  adding: string | null;
  fail: (e: unknown) => void;
}) {
  const { source } = s;
  return (
    <article className="card source-card">
      {source.cover && <OutsidePicture service={source.catalog} id={source.cover} label={`Cover of ${source.title}`} />}
      <div>
        <h3>{source.title}</h3>
        <p className="muted small">
          {source.by}
          {source.year && `, ${source.year}`}
        </p>
        {s.relevance && (
          <p>
            <strong>Why it fits:</strong> {s.relevance}
          </p>
        )}
        {s.view && (
          <p>
            <strong>Its angle:</strong> {s.view}
          </p>
        )}
        {!s.relevance && <p className="muted">A search result. Your AI gave no reason for it.</p>}
        <p className="small">
          <strong>What {CATALOG[source.catalog]} lists:</strong> {source.facts.join(". ")}.
        </p>
        <p className="muted small">
          {accepted
            ? `Accepted on ${new Date(accepted.accepted_at).toLocaleDateString()}. An outside source, not part of your books.`
            : "The AI judged this from the catalog entry. It has not read the work."}
        </p>
        <div className="row">
          {onAccept && (
            <button className="btn primary" onClick={onAccept}>
              <Check size={13} /> Accept
            </button>
          )}
          {source.catalog === "arxiv" && (
            <button className="btn" disabled={adding !== null} onClick={() => onAdd(source.id, source.title)}>
              {adding === source.id ? <Loader2 size={13} className="spin" /> : <Download size={13} />} {adding === source.id ? "Adding" : "Add to library"}
            </button>
          )}
          <PageLink url={source.url} fail={fail}>
            {source.catalog === "arxiv" ? "Read at arXiv" : "Find it at Open Library"}
          </PageLink>
          {onRemove && (
            <button className="btn ghost" onClick={onRemove}>
              <Trash2 size={12} /> Remove
            </button>
          )}
        </div>
      </div>
    </article>
  );
}

export function Discover({ topic, why, onAdd, fail }: Topic & { onAdd: (id: string, title: string) => Promise<void>; fail: (e: unknown) => void }) {
  const [words, setWords] = useState(topic);
  const [found, setFound] = useState<SuggestedSource[] | null>(null);
  const [problems, setProblems] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [mine, setMine] = useState<AcceptedSource[]>([]);
  const [on, allow] = useOutside(fail);
  const [adding, setAdding] = useState<string | null>(null);
  const add = (id: string, title: string) => {
    setAdding(id);
    onAdd(id, title).finally(() => setAdding(null));
  };
  const load = useCallback(() => api.acceptedSources().then((all) => setMine(all.filter((a) => a.topic === topic)), fail), [topic, fail]);
  useEffect(() => {
    load();
  }, [load]);

  const search = async () => {
    setBusy(true);
    setFound(null);
    try {
      const d = await api.findSources(topic, why, words);
      setFound(d.sources);
      setProblems(d.problems);
    } catch (e) {
      fail(e);
    }
    setBusy(false);
  };
  const accept = (s: SuggestedSource) => api.acceptSource(topic, s).then(load, fail);
  const has = (s: SuggestedSource) => mine.some((m) => m.source.id === s.source.id);
  const open = found?.filter((s) => !has(s));
  return (
    <div className="page papers">
      <div className="hero">
        <h1>{topic}</h1>
        <p>{why || "Books and papers from outside your library."}</p>
      </div>
      {mine.length > 0 && (
        <section aria-label="Accepted sources">
          <h2>Sources you accepted</h2>
          {mine.map((m) => (
            <SourceCard key={m.record_id} s={m} accepted={m} onAdd={add} adding={adding} onRemove={() => api.removeSource(m.record_id).then(load, fail)} fail={fail} />
          ))}
        </section>
      )}
      <OutsideGate service="open_library" fail={fail}>
        <form
          className="paper-search"
          onSubmit={(e) => {
            e.preventDefault();
            search();
          }}
        >
          <input value={words} onChange={(e) => setWords(e.target.value)} aria-label="Words to search for" />
          <button className="btn primary" disabled={busy || !words.trim()}>
            {busy ? <Loader2 size={14} className="spin" /> : <Search size={14} />} {busy ? "Looking" : "Find sources"}
          </button>
        </form>
        {on && (
          <label className="also-arxiv small">
            <input type="checkbox" checked={on.includes("arxiv")} onChange={(e) => allow("arxiv", e.target.checked)} /> Also send these words to
            arXiv for research papers
          </label>
        )}
        <div aria-live="polite">
          {problems.map((p) => (
            <p className="stale-note" key={p}>
              {p}
            </p>
          ))}
          {found?.length === 0 && !problems.length && <p className="muted">The catalogs list nothing for these words. Try fewer or broader ones.</p>}
          {open?.map((s) => (
            <SourceCard key={s.source.id} s={s} onAccept={() => accept(s)} onAdd={add} adding={adding} fail={fail} />
          ))}
        </div>
        <p className="muted small">This page links to catalogs. It never downloads or buys a book.</p>
      </OutsideGate>
    </div>
  );
}
