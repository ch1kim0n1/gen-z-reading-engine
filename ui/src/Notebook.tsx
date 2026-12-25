import Help from "./Help";
import { BookOpen, Download, Plus, Trash2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { api, type Marked, type Note } from "./api";

const BLANK: Note = { id: "", title: "", body: "", sources: [], updated_at: "" };

// Writing not yet confirmed on disk. It outlives the page, so leaving a note or
// the notebook loses nothing, and one save runs at a time.
const drafts = new Map<string, Note>();
let saving = false;

async function drain(fail: (e: unknown) => void) {
  if (saving) return;
  saving = true;
  // One note that can't be saved must not hold up the others.
  const failed = new Set<Note>();
  for (;;) {
    const next = [...drafts].find(([, n]) => !failed.has(n));
    if (!next) break;
    const [id, note] = next;
    try {
      await api.saveNote(note);
    } catch (e) {
      failed.add(note); // Stays in the queue; the next keystroke tries again.
      // Deleted or typed over meanwhile: nothing to report.
      if (drafts.get(id) === note) fail(e);
      continue;
    }
    if (drafts.get(id) === note) drafts.delete(id);
  }
  saving = false;
}

type Open = (bookId: string, bookTitle: string, page: number, find: string) => void;

/** The reader's own notes, each linked to the pages it is about (UX21). */
export default function Notebook({ onOpen, fail }: { onOpen: Open; fail: (e: unknown) => void }) {
  const [notes, setNotes] = useState<Note[] | null>(null);
  const [marked, setMarked] = useState<Marked[]>([]);
  const [titles, setTitles] = useState<Record<string, string>>({});
  const [openId, setOpenId] = useState<string | null>(null);
  const [words, setWords] = useState("");
  const adding = useRef(false);
  const [savedTo, setSavedTo] = useState("");

  useEffect(() => {
    api.notebook().then((all) => setNotes(all.map((n) => drafts.get(n.id) ?? n)), fail);
    drain(fail);
    api.allHighlights().then(setMarked, fail);
    api.books().then((b) => setTitles(Object.fromEntries(b.map((x) => [x.id, x.title]))), fail);
  }, [fail]);

  if (!notes) return null;
  const note = notes.find((n) => n.id === openId);
  const has = (...parts: string[]) => parts.join(" ").toLowerCase().includes(words.trim().toLowerCase());
  const shown = notes.filter((n) => has(n.title, n.body));

  const add = (from: Note) => {
    if (adding.current) return;
    adding.current = true;
    api
      .saveNote(from)
      .then((saved) => {
        setNotes((all) => [saved, ...(all ?? [])]);
        setOpenId(saved.id);
        setWords("");
      }, fail)
      .finally(() => (adding.current = false));
  };
  const edit = (next: Note) => {
    setNotes((all) => (all ?? []).map((n) => (n.id === next.id ? next : n)));
    drafts.set(next.id, next);
    drain(fail);
  };
  const remove = (gone: Note) => {
    const unsaved = drafts.get(gone.id);
    drafts.delete(gone.id);
    api.deleteNote(gone.id).then(
      () => {
        setNotes((all) => (all ?? []).filter((n) => n.id !== gone.id));
        setOpenId(null);
      },
      (e) => {
        if (unsaved) drafts.set(gone.id, unsaved);
        fail(e);
      },
    );
  };

  return (
    <div className="page notebook">
      <h1>Notebook <Help of="notebook" /></h1>
      <div className="notebook-cols">
        <nav aria-label="Notes">
          <button className="btn primary" onClick={() => add(BLANK)}>
            <Plus size={14} /> New note
          </button>
          <input type="search" placeholder="Find a note or highlight" aria-label="Find a note or highlight" value={words} onChange={(e) => setWords(e.target.value)} />
          {shown.map((n) => (
            <button key={n.id} className={`notebook-item${n.id === openId ? " on" : ""}`} aria-current={n.id === openId} onClick={() => setOpenId(n.id)}>
              <strong>{n.title || "Untitled"}</strong>
              <span className="muted">{n.body.slice(0, 80)}</span>
            </button>
          ))}
        </nav>
        <div>
          {note ? (
            <Editor
              key={note.id}
              note={note}
              onEdit={edit}
              onRemove={() => remove(note)}
              onExport={() => api.exportNote(note).then((path) => setSavedTo(path ? "Saved." : ""), fail)}
            >
              {(sources, unlink) =>
                sources.map((s, i) => (
                  <span key={i} className="notebook-source">
                    <button className="btn" disabled={!titles[s.book_id]} onClick={() => onOpen(s.book_id, titles[s.book_id], s.page, "")}>
                      <BookOpen size={13} /> {titles[s.book_id] ?? "Removed book"} · page {s.page}
                    </button>
                    <button className="btn ghost" aria-label={`Unlink page ${s.page}`} onClick={() => unlink(i)}>
                      ×
                    </button>
                  </span>
                ))
              }
            </Editor>
          ) : (
            <p className="muted">Pick a note, start a new one, or start one from a highlight below.</p>
          )}
          <p role="status" className="muted">
            {savedTo}
          </p>
          <h2>From your books</h2>
          {marked.length === 0 && <p className="muted">Highlight a passage while reading and it shows up here.</p>}
          {marked
            .filter((m) => has(m.text, m.note, m.book_title))
            .map((m, i) => (
              <blockquote key={i} className="notebook-mark">
                “{m.text}”{m.note && <p>{m.note}</p>}
                <button className="btn ghost" onClick={() => onOpen(m.book_id, m.book_title, m.page, m.text)}>
                  {m.book_title} · page {m.page}
                </button>
                <button
                  className="btn ghost"
                  onClick={() => add({ ...BLANK, title: m.book_title, body: `“${m.text}”\n\n${m.note}`, sources: [{ book_id: m.book_id, page: m.page }] })}
                >
                  Start a note
                </button>
              </blockquote>
            ))}
        </div>
      </div>
    </div>
  );
}

/** Every change is saved as it is made. */
function Editor({
  note,
  onEdit,
  onRemove,
  onExport,
  children,
}: {
  note: Note;
  onEdit: (n: Note) => void;
  onRemove: () => void;
  onExport: () => void;
  children: (sources: Note["sources"], unlink: (i: number) => void) => React.ReactNode;
}) {
  const [sure, setSure] = useState(false);
  // WebKit does not focus a clicked button, so the question also times out.
  useEffect(() => {
    if (!sure) return;
    const t = setTimeout(() => setSure(false), 4000);
    return () => clearTimeout(t);
  }, [sure]);
  const edit = (patch: Partial<Note>) => onEdit({ ...note, ...patch });
  return (
    <div className="notebook-editor">
      <input className="notebook-title" aria-label="Title" placeholder="Title" maxLength={200} value={note.title} onChange={(e) => edit({ title: e.target.value })} />
      <textarea aria-label="Note" placeholder="Write your note" maxLength={50000} value={note.body} onChange={(e) => edit({ body: e.target.value })} />
      <div className="notebook-sources">{children(note.sources, (i) => edit({ sources: note.sources.filter((_, k) => k !== i) }))}</div>
      <button className="btn ghost" onClick={onExport}>
        <Download size={13} /> Export as a file
      </button>
      <button
        className="btn ghost"
        onClick={() => {
          if (!sure) return setSure(true);
          onRemove();
        }}
        onBlur={() => setSure(false)}
      >
        <Trash2 size={13} /> {sure ? "Delete for good?" : "Delete note"}
      </button>
    </div>
  );
}
