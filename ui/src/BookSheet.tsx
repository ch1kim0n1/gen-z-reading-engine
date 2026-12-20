import * as Dialog from "@radix-ui/react-dialog";
import { Plus, Sparkles, Trash2, X } from "lucide-react";
import { useEffect, useState } from "react";
import { api, type BookCard, type Organization, type RemovalPreview } from "./api";
import { useFocusBack } from "./Comfort";
import { Cover } from "./App";
import { player } from "./player";

const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? "" : "s"}`;

/** Labels you can switch on and off, plus a field to add a new one. */
function Labels({
  label,
  on,
  all,
  onChange,
  action,
}: {
  label: string;
  on: string[];
  all: string[];
  onChange: (v: string[]) => void;
  action?: React.ReactNode;
}) {
  const [draft, setDraft] = useState("");
  const has = (x: string) => on.some((o) => o.toLowerCase() === x.toLowerCase());
  const options = [...on, ...all.filter((a) => !has(a))];
  const add = () => {
    const v = draft.trim().replace(/\s+/g, " ");
    if (v && !has(v)) onChange([...on, v]);
    setDraft("");
  };
  return (
    <fieldset className="labels">
      <div className="labels-head">
        <legend>{label}</legend>
        {action}
      </div>
      <div className="chips">
        {options.map((x) => (
          <button
            key={x}
            className={`chip${has(x) ? " on" : ""}`}
            aria-pressed={has(x)}
            onClick={() => onChange(has(x) ? on.filter((o) => o !== x) : [...on, x])}
          >
            {x}
          </button>
        ))}
        <form
          className="chip-add"
          onSubmit={(e) => {
            e.preventDefault();
            add();
          }}
        >
          <input
            value={draft}
            maxLength={40}
            placeholder={`New ${label.toLowerCase().replace(/s$/, "")}`}
            aria-label={`New ${label.toLowerCase().replace(/s$/, "")}`}
            onChange={(e) => setDraft(e.target.value)}
          />
          <button className="btn icon-btn" aria-label="Add" disabled={!draft.trim()}>
            <Plus size={14} />
          </button>
        </form>
      </div>
    </fieldset>
  );
}

/** One book's settings: its collections and tags, other editions, and removal. */
export default function BookSheet({
  book,
  onClose,
  onOpenEdition,
  fail,
}: {
  book: BookCard;
  onClose: (changed: boolean) => void;
  onOpenEdition: (id: string) => void;
  fail: (e: unknown) => void;
}) {
  const focusBack = useFocusBack();
  const [org, setOrg] = useState<Organization | null>(null);
  const [suggesting, setSuggesting] = useState(false);
  const [removing, setRemoving] = useState<RemovalPreview | null>(null);
  const [changed, setChanged] = useState(false);

  useEffect(() => {
    api.organization(book.id).then(setOrg, fail);
  }, [book.id, fail]);

  const save = (collections: string[], tags: string[]) => {
    setOrg((o) => o && { ...o, collections, tags });
    setChanged(true);
    api.organize(book.id, collections, tags).catch(fail);
  };
  const suggest = async () => {
    if (!org) return;
    setSuggesting(true);
    try {
      const s = await api.suggestLabels(book.id);
      const merge = (a: string[], b: string[]) => [...a, ...b.filter((x) => !a.some((y) => y.toLowerCase() === x.toLowerCase()))];
      save(merge(org.collections, s.collections), merge(org.tags, s.tags));
    } catch (e) {
      fail(e);
    }
    setSuggesting(false);
  };
  const remove = async (keep: boolean) => {
    try {
      await api.removeBook(book.id, keep);
      if (!keep) player.forgetBook(book.id);
      onClose(true);
    } catch (e) {
      fail(e);
    }
  };

  return (
    <Dialog.Root open onOpenChange={(o) => !o && onClose(changed)}>
      <Dialog.Portal>
        <Dialog.Overlay className="overlay">
          <Dialog.Content onCloseAutoFocus={focusBack} className="modal book-sheet" aria-describedby={undefined}>
            <header className="sheet-head">
              <Cover bookId={book.id} title={book.title} author={book.creators[0]} />
              <div>
                <Dialog.Title asChild>
                  <h2>{book.title}</h2>
                </Dialog.Title>
                <p className="muted">
                  {[book.creators.join(", "), book.format === "epub" ? "EPUB" : `PDF, ${book.pages} pages`].filter(Boolean).join(" · ")}
                </p>
              </div>
              <Dialog.Close className="sheet-close" aria-label="Close">
                <X size={16} />
              </Dialog.Close>
            </header>
            {!org ? (
              <p className="muted">Loading…</p>
            ) : removing ? (
              <div className="remove-confirm">
                <h3>Remove this book?</h3>
                <p>
                  You have {plural(removing.passed, "completed concept")}, {plural(removing.lessons, "lesson")},{" "}
                  {plural(removing.highlights, "highlight")}, {plural(removing.questions, "answered question")},{" "}
                  {plural(removing.drawings, "drawing")} and {plural(removing.recordings, "recording")} in it.
                  {removing.editions > 0 &&
                    ` Your other ${removing.editions === 1 ? "edition" : "editions"} of this book stay${removing.editions === 1 ? "s" : ""}, with ${removing.editions === 1 ? "its" : "their"} own lessons and notes.`}{" "}
                  Other books are not touched.
                </p>
                <div className="remove-options">
                  <button className="btn" onClick={() => remove(true)}>
                    Keep my lessons and notes
                    <span className="muted">Deletes only the original file. Printed pages can't be shown after this.</span>
                  </button>
                  <button className="btn danger" onClick={() => remove(false)}>
                    Remove everything
                    <span className="muted">The book, its file, lessons, comics, pictures, audio, notes and progress. This can't be undone.</span>
                  </button>
                </div>
                <button className="btn ghost" onClick={() => setRemoving(null)}>
                  Cancel
                </button>
              </div>
            ) : (
              <>
                <section className="sheet-group">
                  <Labels
                    label="Collections"
                    on={org.collections}
                    all={org.all_collections}
                    onChange={(c) => save(c, org.tags)}
                    action={
                      <button className="link-btn" onClick={suggest} disabled={suggesting}>
                        <Sparkles size={12} /> {suggesting ? "Thinking…" : "Suggest with AI"}
                      </button>
                    }
                  />
                  <Labels label="Tags" on={org.tags} all={org.all_tags} onChange={(t) => save(org.collections, t)} />
                </section>
                {org.editions.length > 0 && (
                  <section className="sheet-group editions">
                    <h3>Other editions in your library</h3>
                    {org.editions.map((e) => (
                      <button key={e.id} className="chip" onClick={() => onOpenEdition(e.id)}>
                        {e.format === "epub" ? "EPUB" : `PDF, ${e.pages} pages`}
                      </button>
                    ))}
                  </section>
                )}
                <div className="sheet-foot">
                  <button className="btn ghost danger" onClick={() => api.removalPreview(book.id).then(setRemoving, fail)}>
                    <Trash2 size={14} /> Remove from library
                  </button>
                </div>
              </>
            )}
          </Dialog.Content>
        </Dialog.Overlay>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
