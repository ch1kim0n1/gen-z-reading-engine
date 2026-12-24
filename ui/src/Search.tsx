import * as Dialog from "@radix-ui/react-dialog";
import { GraduationCap, CornerDownRight, FileText, Highlighter, Search as SearchIcon, X } from "lucide-react";
import { Fragment, useEffect, useRef, useState } from "react";
import { api, type BookCard, type SearchAnswer, type SearchResults } from "./api";
import { useFocusBack } from "./Comfort";

/** "<word>" markers from the index become <mark>; the text itself is verbatim. */
// ponytail: a literal "<" or ">" in a book's text is read as a marker.
function Snippet({ text }: { text: string }) {
  return (
    <>
      {text.split(/(<[^<>]*>)/).map((part, i) =>
        part.startsWith("<") && part.endsWith(">") ? <mark key={i}>{part.slice(1, -1)}</mark> : <Fragment key={i}>{part}</Fragment>,
      )}
    </>
  );
}

/** The longest unbroken run of a snippet, to find and mark on the page. */
export function findText(snippet: string): string {
  const runs = snippet.replace(/[<>]/g, "").split("…").map((r) => r.trim());
  const best = runs.sort((a, b) => b.length - a.length)[0] ?? "";
  // A cut-off last word won't match the page; drop it.
  return best.length > 200 ? best.slice(0, best.lastIndexOf(" ")) : best;
}

type Scope = { kind: "all" } | { kind: "book"; id: string; title: string } | { kind: "collection"; name: string };

export default function Search({
  commands,
  book,
  onOpen,
  onLesson,
  onClose,
}: {
  /** Places the same field can jump to. */
  commands: { name: string; run: () => void }[];
  /** The book open right now, to search just it. */
  book: { id: string; title: string } | null;
  onOpen: (bookId: string, bookTitle: string, page: number, find: string) => void;
  onLesson: (bookId: string, bookTitle: string, chapter: number, concept: number, readFirst: boolean) => void;
  onClose: () => void;
}) {
  const focusBack = useFocusBack();
  const [query, setQuery] = useState("");
  const [scope, setScope] = useState<Scope>(book ? { kind: "book", ...book } : { kind: "all" });
  const [collections, setCollections] = useState<string[]>([]);
  const [found, setFound] = useState<SearchResults | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [asked, setAsked] = useState<SearchAnswer | "asking" | null>(null);
  const asking = asked === "asking";
  const places = query.trim() ? commands.filter((c) => c.name.toLowerCase().includes(query.trim().toLowerCase())) : [];
  const wanted = JSON.stringify([query, scope]);
  // The words and scope that had nothing, so their results are from every book.
  const [widenedFor, setWidenedFor] = useState("");
  const widened = widenedFor === wanted;
  // An answer belongs to the words and scope it was asked with.
  const latest = useRef(wanted);
  useEffect(() => {
    latest.current = wanted;
    setAsked(null);
    setError(null);
  }, [wanted]);
  const inScope = () => [scope.kind === "book" ? scope.id : null, scope.kind === "collection" ? scope.name : null] as const;
  const ask = () => {
    setAsked("asking");
    setError(null);
    api.answerSearch(query, ...(widened ? ([null, null] as const) : inScope())).then(
      (a) => latest.current === wanted && setAsked(a),
      (e) => latest.current === wanted && (setAsked(null), setError(String(e))),
    );
  };

  useEffect(() => {
    api.books().then((b: BookCard[]) => setCollections([...new Set(b.flatMap((x) => x.collections))].sort()), () => {});
  }, []);

  useEffect(() => {
    if (query.trim().length < 2) return setFound(null);
    let live = true;
    const t = setTimeout(() => {
      const show = (r: SearchResults, all: boolean) => live && (setFound(r), setWidenedFor(all ? wanted : ""), setError(null));
      const no = (e: unknown) => live && setError(String(e));
      api.search(query, ...inScope()).then((r) => {
        if (r.results.length || scope.kind === "all") return show(r, false);
        api.search(query, null, null).then((all) => show(all, true), no);
      }, no);
    }, 250);
    return () => {
      live = false;
      clearTimeout(t);
    };
  }, [query, scope, wanted]);

  const chip = (s: Scope, label: string) => {
    const on = JSON.stringify(s) === JSON.stringify(scope);
    return (
      <button key={label} className={`chip${on ? " on" : ""}`} aria-pressed={on} onClick={() => setScope(s)}>
        {label}
      </button>
    );
  };

  return (
    <Dialog.Root open onOpenChange={(o) => !o && onClose()}>
      <Dialog.Portal>
        <Dialog.Overlay className="overlay">
          <Dialog.Content onCloseAutoFocus={focusBack} className="modal search-sheet" aria-describedby={undefined}>
            <Dialog.Title className="sr-only">Search your books</Dialog.Title>
            <div className="search-field">
              <SearchIcon size={17} aria-hidden />
              <input
                autoFocus
                value={query}
                placeholder="Search pages and your notes"
                aria-label="Search pages and your notes"
                onChange={(e) => setQuery(e.target.value)}
                onKeyDown={(e) => {
                  // Enter goes to a place only when its name is being typed.
                  if (e.key !== "Enter" || e.nativeEvent.isComposing) return;
                  places.find((c) => query.trim().length > 1 && c.name.toLowerCase().startsWith(query.trim().toLowerCase()))?.run();
                }}
              />
              <Dialog.Close className="btn ghost" aria-label="Close">
                <X size={15} />
              </Dialog.Close>
            </div>
            <div className="chips" role="group" aria-label="Search in">
              {chip({ kind: "all" }, "All books")}
              {book && chip({ kind: "book", ...book }, book.title)}
              {collections.map((c) => chip({ kind: "collection", name: c }, c))}
            </div>
            <div className="search-results" aria-live="polite">
              {places.map((c) => (
                <button key={c.name} className="search-hit" onClick={c.run}>
                  <span className="search-where">
                    <CornerDownRight size={13} aria-hidden /> Go to {c.name}
                  </span>
                </button>
              ))}
              {error && <p className="muted">{error}</p>}
              {found?.results.some((r) => r.kind === "page") && (asked === null || asking) && (
                <button className="btn" disabled={asking} onClick={ask}>
                  {asking ? "Reading the pages…" : "Answer from these pages"}
                </button>
              )}
              {asked && asked !== "asking" && (
                <div className="search-answer">
                  {asked.answer.paragraphs.map((p, i) => (
                    <p key={i}>{p}</p>
                  ))}
                  {asked.answer.quotes.map((q, i) => {
                    const s = q.verified && q.page ? asked.sources[q.page - 1] : undefined;
                    return (
                      <blockquote key={i}>
                        “{q.text}”
                        {s ? (
                          <button className="btn ghost" onClick={() => onOpen(s.book_id, s.book_title, s.page, q.text)}>
                            {s.book_title} · page {s.page}
                          </button>
                        ) : (
                          <span className="muted"> Not found word for word in the pages.</span>
                        )}
                      </blockquote>
                    );
                  })}
                </div>
              )}
              {widened && !!found?.results.length && (
                <p className="muted">Nothing in {scope.kind === "book" ? "this book" : "this collection"}. Showing all books.</p>
              )}
              {found && found.results.length === 0 && <p className="muted">Nothing found. Try other words.</p>}
              {found?.results.map((r, i) => (
                <button
                  key={i}
                  className="search-hit"
                  onClick={() =>
                    r.lesson
                      ? onLesson(r.book_id, r.book_title, ...r.lesson)
                      : onOpen(r.book_id, r.book_title, r.page, findText(r.snippet))
                  }
                >
                  <span className="search-where">
                    {r.kind === "lesson" ? (
                      <GraduationCap size={13} aria-label="Lesson" />
                    ) : r.kind === "note" ? (
                      <Highlighter size={13} aria-label="Your highlight" />
                    ) : (
                      <FileText size={13} aria-label="Page" />
                    )}
                    {r.book_title} · {r.lesson ? "lesson" : `page ${r.page}`}
                  </span>
                  <span className="search-snippet">
                    <Snippet text={r.snippet} />
                  </span>
                </button>
              ))}
              {found && (
                <p className="search-foot muted">
                  {found.meaning
                    ? "Matched by words and by meaning."
                    : "Matched by words. Download the search model in Settings > Models to also find passages by meaning."}
                </p>
              )}
            </div>
          </Dialog.Content>
        </Dialog.Overlay>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
