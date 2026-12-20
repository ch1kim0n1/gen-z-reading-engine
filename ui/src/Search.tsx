import * as Dialog from "@radix-ui/react-dialog";
import { FileText, Highlighter, Search as SearchIcon, X } from "lucide-react";
import { Fragment, useEffect, useState } from "react";
import { api, type BookCard, type SearchResults } from "./api";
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
  book,
  onOpen,
  onClose,
}: {
  /** The book open right now, to search just it. */
  book: { id: string; title: string } | null;
  onOpen: (bookId: string, bookTitle: string, page: number, find: string) => void;
  onClose: () => void;
}) {
  const focusBack = useFocusBack();
  const [query, setQuery] = useState("");
  const [scope, setScope] = useState<Scope>(book ? { kind: "book", ...book } : { kind: "all" });
  const [collections, setCollections] = useState<string[]>([]);
  const [found, setFound] = useState<SearchResults | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api.books().then((b: BookCard[]) => setCollections([...new Set(b.flatMap((x) => x.collections))].sort()), () => {});
  }, []);

  useEffect(() => {
    if (query.trim().length < 2) return setFound(null);
    let live = true;
    const t = setTimeout(() => {
      api
        .search(query, scope.kind === "book" ? scope.id : null, scope.kind === "collection" ? scope.name : null)
        .then((r) => live && (setFound(r), setError(null)), (e) => live && setError(String(e)));
    }, 250);
    return () => {
      live = false;
      clearTimeout(t);
    };
  }, [query, scope]);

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
              {error && <p className="muted">{error}</p>}
              {found && found.results.length === 0 && <p className="muted">Nothing found. Try other words.</p>}
              {found?.results.map((r, i) => (
                <button key={i} className="search-hit" onClick={() => onOpen(r.book_id, r.book_title, r.page, findText(r.snippet))}>
                  <span className="search-where">
                    {r.kind === "note" ? <Highlighter size={13} aria-label="Your highlight" /> : <FileText size={13} aria-label="Page" />}
                    {r.book_title} · page {r.page}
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
