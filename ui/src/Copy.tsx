import { useEffect, useState } from "react";
import { FolderInput, FolderOutput } from "lucide-react";
import { api, errorText, type BookCard, type ComingCopy, type LeftOut, type SavedCopy } from "./api";

export const count = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;
export const size = (bytes: number) => (bytes < 1e6 ? `${Math.max(1, Math.round(bytes / 1e3))} KB` : `${(bytes / 1e6).toFixed(1)} MB`);

function Reasons({ items }: { items: LeftOut[] }) {
  if (!items.length) return null;
  return (
    <details className="left-out">
      <summary>Left out, and why ({items.length})</summary>
      <ul>
        {items.map((l, i) => (
          <li key={i}>
            <strong>{l.what}</strong>
            <span className="muted">{l.why}</span>
          </li>
        ))}
      </ul>
    </details>
  );
}

/** Save books and what was made from them to one file, or bring such a file in. */
export function CopySettings({ fail }: { fail: (e: unknown) => void }) {
  const [books, setBooks] = useState<BookCard[] | null>(null);
  const [off, setOff] = useState<string[]>([]);
  const [sharing, setSharing] = useState(false);
  const [busy, setBusy] = useState<"save" | "open" | "add" | null>(null);
  const [saved, setSaved] = useState<SavedCopy | null>(null);
  const [coming, setComing] = useState<ComingCopy | null>(null);
  const [added, setAdded] = useState<string | null>(null);
  const [problem, setProblem] = useState("");

  const load = () => api.books().then(setBooks, fail);
  useEffect(() => void load(), []); // eslint-disable-line react-hooks/exhaustive-deps

  const run = async (what: NonNullable<typeof busy>, work: () => Promise<void>) => {
    setBusy(what);
    setProblem("");
    try {
      await work();
    } catch (e) {
      setProblem(errorText(e));
    } finally {
      setBusy(null);
    }
  };
  if (!books) return null;
  const chosen = books.filter((b) => !off.includes(b.id)).map((b) => b.id);
  const news = coming?.books.filter((b) => !b.here) ?? [];
  const here = coming?.books.filter((b) => b.here) ?? [];

  const save = () =>
    run("save", async () => {
      setSaved(null);
      setSaved(await api.saveCopy(chosen, sharing));
    });
  const look = () =>
    run("open", async () => {
      setAdded(null);
      setComing(await api.openCopy());
    });
  const add = () =>
    run("add", async () => {
      const r = await api.bringInCopy(coming!.path);
      setComing(null);
      setAdded(`${count(r.books, "book")} added to your library.`);
      window.dispatchEvent(new Event("library-changed"));
      await load();
    });

  return (
    <>
      <h3>Copy your library</h3>
      <p className="sub">Put your books and everything made from them in one file, and open it on another computer.</p>
      {problem && (
        <p className="problem" role="alert">
          {problem}
        </p>
      )}
      <section className="setting">
        <strong>Save a copy</strong>
        <div className="segmented" role="radiogroup" aria-label="Who the copy is for">
          <button role="radio" aria-checked={!sharing} className={sharing ? "" : "on"} onClick={() => (setSharing(false), setSaved(null))}>
            For me
          </button>
          <button role="radio" aria-checked={sharing} className={sharing ? "on" : ""} onClick={() => (setSharing(true), setSaved(null))}>
            To share
          </button>
        </div>
        <p className="muted">
          {sharing
            ? "Lessons, maps, comics and drawings, with short quotes only. The books stay out, and so do your notes, questions, answers, progress and audio. Lessons were written for your goals and interests, so read them before you share. To read along, the other person adds the same file of each book."
            : "Books, lessons, comics, audio, notes, answers and progress. The file is not locked: anyone who gets it can read it, so keep it to yourself."}
        </p>
        {books.length > 0 ? (
          <fieldset className="copy-books">
            <legend className="sr-only">Books to copy</legend>
            {books.map((b) => (
              <label key={b.id}>
                <input
                  type="checkbox"
                  checked={!off.includes(b.id)}
                  onChange={(e) => (setSaved(null), setOff(e.target.checked ? off.filter((x) => x !== b.id) : [...off, b.id]))}
                />
                {b.title}
              </label>
            ))}
          </fieldset>
        ) : (
          <p className="muted">Your library has no books yet.</p>
        )}
        <button className="btn primary" disabled={!!busy || !chosen.length} onClick={save}>
          <FolderOutput size={15} /> {busy === "save" ? "Saving…" : `Save ${count(chosen.length, "book")}`}
        </button>
        {saved && (
          <div role="status">
            <p>
              Saved {count(saved.books, "book")}, {size(saved.bytes)}.
              <br />
              <span className="muted copy-path">{saved.path}</span>
            </p>
            <Reasons items={saved.left_out} />
          </div>
        )}
      </section>
      <section className="setting">
        <strong>Bring in a copy</strong>
        <p className="muted">Adds the books you don't have yet. Books already here stay as they are.</p>
        <button className="btn ghost" disabled={!!busy} onClick={look}>
          <FolderInput size={15} /> {busy === "open" ? "Checking the file…" : "Choose a file"}
        </button>
        {coming && (
          <div role="status">
            <p>
              Made {new Date(coming.created_at).toLocaleDateString()}
              {coming.sharing ? " to share" : ""}. {news.length > 0 ? "New here:" : "You already have every book in it."}
            </p>
            {news.length > 0 && (
              <>
                <ul className="copy-list">
                  {news.map((b, i) => (
                    <li key={i}>{b.title}</li>
                  ))}
                </ul>
                <p className="muted">
                  With {count(coming.lessons, "lesson")}, {count(coming.recordings, "recording")} and {count(coming.drawings, "drawing")}.
                </p>
              </>
            )}
            {here.length > 0 && news.length > 0 && <p className="muted">Already here: {here.map((b) => b.title).join(", ")}.</p>}
            <Reasons items={coming.left_out} />
            {news.length > 0 && (
              <button className="btn primary" disabled={!!busy} onClick={add}>
                {busy === "add" ? "Adding…" : `Add ${count(news.length, "book")}`}
              </button>
            )}
          </div>
        )}
        {added && <p role="status">{added}</p>}
      </section>
    </>
  );
}
