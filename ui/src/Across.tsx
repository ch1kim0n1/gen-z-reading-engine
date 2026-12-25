import Help from "./Help";
import Start from "./Start";
import { BookOpen, Pencil, Scissors, Sparkles, Trash2 } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { KeptBack } from "./Privacy";
import { api, type ConceptRef, type GraphEdit, type GraphView, type LinkKind } from "./api";
import { BookWorld, Cover, Thinking } from "./App";

const KINDS: { kind: LinkKind; label: string }[] = [
  { kind: "disagrees", label: "Disagrees" },
  { kind: "agrees", label: "Agrees" },
  { kind: "builds_on", label: "Builds on" },
  { kind: "example_of", label: "Example of" },
];

function Pages({ c, onRead }: { c: ConceptRef; onRead: (c: ConceptRef) => void }) {
  return (
    <button className="badge link" onClick={() => onRead(c)} aria-label={`Read pages ${c.pages[0]} to ${c.pages[1]} of ${c.book_title}`}>
      <BookOpen size={11} /> pages {c.pages[0]}–{c.pages[1]}
    </button>
  );
}

function Concept({ c, onRead }: { c: ConceptRef; onRead: (c: ConceptRef) => void }) {
  return (
    <span className="across-concept">
      <Cover bookId={c.book_id} title={c.book_title} />
      <span>
        <strong>{c.title}</strong>
        <span className="muted">
          {c.book_title}, {c.chapter_title}
        </span>
        <Pages c={c} onRead={onRead} />
      </span>
    </span>
  );
}

/**
 * Across your books: ideas several books share (each book's own take kept),
 * where their concepts agree, disagree or build on each other, and the
 * reader's corrections. A collection works as a workspace: books outside it
 * are left out of everything here.
 */
export default function Across({ onLibrary,
  onRead,
  fail,
}: { onLibrary: () => void;
  onRead: (bookId: string, bookTitle: string, page: number) => void;
  fail: (e: unknown) => void;
}) {
  const [scope, setScope] = useState<string | null>(null);
  const [collections, setCollections] = useState<string[]>([]);
  const [view, setView] = useState<GraphView | null>(null);
  const [busy, setBusy] = useState(false);
  const [filter, setFilter] = useState<string>("all");
  const [renaming, setRenaming] = useState<string | null>(null);
  const [merging, setMerging] = useState<{ idea: string; into: string } | null>(null);
  const [draft, setDraft] = useState({ from: "", to: "", kind: "agrees" as LinkKind, why: "" });

  const load = useCallback(() => api.graphView(scope).then(setView, fail), [scope, fail]);
  useEffect(() => {
    load();
    window.addEventListener("comparison-saved", load);
    return () => window.removeEventListener("comparison-saved", load);
  }, [load]);
  useEffect(() => {
    api.books().then((b) => setCollections([...new Set(b.flatMap((x) => x.collections))].sort()), () => {});
  }, []);

  const edit = async (e: GraphEdit) => {
    try {
      await api.graphEdit(e);
      await load();
    } catch (err) {
      fail(err);
    }
  };
  const compare = async () => {
    setBusy(true);
    try {
      const leftOut = await api.compareBooks(scope);
      await load();
      if (leftOut) fail("Your comparison was saved. It leaves out a book removed while the AI worked.");
    } catch (e) {
      fail(e);
    }
    setBusy(false);
  };
  const read = (c: ConceptRef) => onRead(c.book_id, c.book_title, c.pages[0]);

  if (busy)
    return (
      <Thinking
        title="Comparing your books…"
        tip="The AI reads the mapped concepts of each book and finds the ideas they share, and where they agree or disagree."
      />
    );
  if (!view) return null;

  const links = view.links.filter((l) =>
    filter === "all" ? true : filter === "you" || filter === "ai" ? l.by === filter : l.kind === filter,
  );
  links.sort((a, b) => Number(b.kind === "disagrees") - Number(a.kind === "disagrees"));
  const byBook = view.books.map(([id, title]) => ({ title, concepts: view.concepts.filter((c) => c.book_id === id) }));

  return (
    <div className="page across">
      <div className="hero hero-row">
        <div>
          <h1>Across your books <Help of="across" /></h1>
          <p>Ideas your books share, and where they agree or disagree. Each book keeps its own take.</p>
        </div>
        <div className="hero-actions">
          <button className="btn primary" onClick={compare} disabled={view.books.length < 2}>
            <Sparkles size={14} /> {view.ideas.length || view.links.length ? "Compare again" : "Find shared ideas"}
          </button>
        </div>
      </div>
      <KeptBack />
      {view.books.length < 2 && <Start title="This page compares two or more books" books={2} then="Map a chapter in each, then press Find shared ideas here" onLibrary={onLibrary} />}
      {collections.length > 0 && (
        <div className="chips" role="group" aria-label="Books to include">
          <button className={`chip${scope === null ? " on" : ""}`} aria-pressed={scope === null} onClick={() => setScope(null)}>
            All books
          </button>
          {collections.map((c) => (
            <button key={c} className={`chip${scope === c ? " on" : ""}`} aria-pressed={scope === c} onClick={() => setScope(c)}>
              {c}
            </button>
          ))}
        </div>
      )}
      {view.books.length < 2 ? (
        <p className="recent-empty">
          Open a chapter in at least two books{scope ? ` in "${scope}"` : ""} so their concepts are mapped, then compare them
          here.
        </p>
      ) : (
        <>
          <section>
            <h2 className="shelf-name">Shared ideas</h2>
            {view.ideas.length === 0 && <p className="muted">None yet. Press "Find shared ideas".</p>}
            {view.ideas.map((i) => (
              <article key={i.id} className="idea">
                {renaming === i.id ? (
                  <form
                    className="idea-head"
                    onSubmit={(e) => {
                      e.preventDefault();
                      const name = new FormData(e.currentTarget).get("name") as string;
                      setRenaming(null);
                      if (name.trim() && name !== i.name) edit({ op: "rename", idea: i.id, name });
                    }}
                  >
                    <input name="name" defaultValue={i.name} autoFocus maxLength={60} aria-label="Name of this idea" />
                    <button className="btn">Save</button>
                  </form>
                ) : (
                  <div className="idea-head">
                    <h3>{i.name}</h3>
                    <button className="btn ghost icon-btn" aria-label={`Rename ${i.name}`} onClick={() => setRenaming(i.id)}>
                      <Pencil size={13} />
                    </button>
                    {view.ideas.length > 1 && (
                      <select
                        aria-label={`Merge ${i.name} into another idea`}
                        value={merging?.idea === i.id ? merging.into : ""}
                        onChange={(e) => setMerging(e.target.value ? { idea: i.id, into: e.target.value } : null)}
                      >
                        <option value="">Merge into…</option>
                        {view.ideas
                          .filter((other) => other.id !== i.id)
                          .map((other) => (
                            <option key={other.id} value={other.id}>
                              {other.name}
                            </option>
                          ))}
                      </select>
                    )}
                    {merging?.idea === i.id && (
                      <button className="btn" onClick={() => (setMerging(null), edit({ op: "merge", ...merging }))}>
                        Merge (cannot be undone)
                      </button>
                    )}
                  </div>
                )}
                <div className="idea-takes">
                  {i.members.map(([c, take]) => (
                    <BookWorld key={c.id} bookId={c.book_id} className="idea-take">
                      <Concept c={c} onRead={read} />
                      {take && <p className="take">{take}</p>}
                      <button className="btn ghost small" onClick={() => edit({ op: "split", idea: i.id, concept: c.id })}>
                        <Scissors size={12} /> Not the same idea
                      </button>
                    </BookWorld>
                  ))}
                </div>
              </article>
            ))}
          </section>

          <section>
            <h2 className="shelf-name">Links between books</h2>
            <div className="chips" role="group" aria-label="Show links">
              {[["all", "All"], ...KINDS.map((k) => [k.kind, k.label]), ["you", "Yours"], ["ai", "By the AI"]].map(([k, l]) => (
                <button key={k} className={`chip${filter === k ? " on" : ""}`} aria-pressed={filter === k} onClick={() => setFilter(k)}>
                  {l}
                </button>
              ))}
            </div>
            {links.length === 0 && <p className="muted">No links here.</p>}
            {links.map((l) => (
              <div key={l.id} className={`across-link kind-${l.kind}`}>
                <Concept c={l.from} onRead={read} />
                <span className="across-kind">
                  <select
                    aria-label="How they relate"
                    value={l.kind}
                    onChange={(e) => edit({ op: "edit_link", id: l.id, kind: e.target.value as LinkKind, why: l.why })}
                  >
                    {KINDS.map((k) => (
                      <option key={k.kind} value={k.kind}>
                        {k.label}
                      </option>
                    ))}
                  </select>
                  {(l.kind === "builds_on" || l.kind === "example_of") && <i aria-hidden />}
                </span>
                <Concept c={l.to} onRead={read} />
                <p className="take">
                  {l.why} <span className={`badge${l.by === "you" ? " accent" : ""}`}>{l.by === "you" ? "Yours" : "AI"}</span>
                </p>
                <button className="btn ghost icon-btn" aria-label="Remove this link" onClick={() => edit({ op: "remove_link", id: l.id })}>
                  <Trash2 size={13} />
                </button>
              </div>
            ))}
          </section>

          <details className="add-link">
            <summary>Add your own link</summary>
            <div>
            {(["from", "to"] as const).map((end) => (
              <select
                key={end}
                aria-label={end === "from" ? "First concept" : "Second concept"}
                value={draft[end]}
                onChange={(e) => setDraft({ ...draft, [end]: e.target.value })}
              >
                <option value="">{end === "from" ? "First concept…" : "Second concept…"}</option>
                {byBook.map((b) => (
                  <optgroup key={b.title} label={b.title}>
                    {b.concepts.map((c) => (
                      <option key={c.id} value={c.id}>
                        {c.title}
                      </option>
                    ))}
                  </optgroup>
                ))}
              </select>
            ))}
            <select aria-label="How they relate" value={draft.kind} onChange={(e) => setDraft({ ...draft, kind: e.target.value as LinkKind })}>
              {KINDS.map((k) => (
                <option key={k.kind} value={k.kind}>
                  {k.label}
                </option>
              ))}
            </select>
            <input
              placeholder="Why, in a few words"
              aria-label="Why they relate"
              maxLength={160}
              value={draft.why}
              onChange={(e) => setDraft({ ...draft, why: e.target.value })}
            />
            <button
              className="btn"
              disabled={!draft.from || !draft.to}
              onClick={() => edit({ op: "add_link", ...draft }).then(() => setDraft({ from: "", to: "", kind: "agrees", why: "" }))}
            >
              Add link
            </button>
            </div>
          </details>

          {view.history.length > 0 && (
            <details className="history">
              <summary>Change history</summary>
              <ul>
                {view.history.map((h, i) => (
                  <li key={i}>
                    <span className={`badge${h.by === "you" ? " accent" : ""}`}>{h.by === "you" ? "You" : "AI"}</span> {h.what}{" "}
                    <span className="muted">{new Date(h.at).toLocaleString()}</span>
                  </li>
                ))}
              </ul>
            </details>
          )}
        </>
      )}
    </div>
  );
}
