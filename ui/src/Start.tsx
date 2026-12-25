// What an empty page needs before it has anything to show, with what is done ticked.
import { Check } from "lucide-react";
import { useEffect, useState } from "react";
import { api } from "./api";

export default function Start({ title, then, books = 1, onLibrary }: { title: string; then: string; books?: number; onLibrary: () => void }) {
  const [have, setHave] = useState<{ books: number; concepts: number } | null>(null);
  useEffect(() => {
    Promise.all([api.books(), api.knowledgeProfile()]).then(
      ([b, k]) => setHave({ books: b.length, concepts: k.concepts.length }),
      () => setHave({ books: 0, concepts: 0 }),
    );
  }, []);
  if (!have) return null;
  const steps: [string, boolean][] = [
    [books > 1 ? `Add ${books} books (PDF or EPUB) in your Library` : "Add a book (PDF or EPUB) in your Library", have.books >= books],
    ["Open a book, pick a chapter and press Map the concepts", have.concepts > 0],
    [then, false],
  ];
  return (
    <section className="card start-steps">
      <h2 className="block-title">{title}</h2>
      <ol>
        {steps.map(([text, done]) => (
          <li key={text} className={done ? "done" : ""}>
            {text}
            {done && <Check size={14} aria-label="done" />}
          </li>
        ))}
      </ol>
      <button className="btn primary" onClick={onLibrary}>
        Go to your Library
      </button>
    </section>
  );
}

const HIDDEN = "guide-to-manga-hidden";

/** The whole way from an empty app to a drawn comic, on the Library, ticking itself off. */
export function GettingStarted({ books, onSetUpAi, onAdd }: { books: number; onSetUpAi: () => void; onAdd: () => void }) {
  const [hidden, setHidden] = useState(() => !!localStorage.getItem(HIDDEN));
  const [have, setHave] = useState<{ ai: boolean; concepts: boolean; manga: boolean } | null>(null);
  // Settings opens over the Library, so read again when it closes.
  const [settled, setSettled] = useState(0);
  useEffect(() => {
    const again = () => setSettled((n) => n + 1);
    window.addEventListener("settings-closed", again);
    return () => window.removeEventListener("settings-closed", again);
  }, []);
  useEffect(() => {
    if (hidden) return;
    Promise.all([api.getSettings(), api.knowledgeProfile(), api.mangaLibrary()]).then(
      // Settings only, so the Library never asks for the keychain.
      ([s, k, m]) => setHave({ ai: !!s.local_model || (!!s.base_url && !!s.budget_usd), concepts: k.concepts.length > 0, manga: m.length > 0 }),
      () => {},
    );
  }, [hidden, books, settled]);
  if (hidden || !have || have.manga) return null;
  const steps: [string, boolean][] = [
    ["Connect an AI: press Settings, then AI provider", have.ai],
    ["Add a book (PDF or EPUB)", books > 0],
    ["Open the book, pick a chapter and press Map the concepts", have.concepts],
    ["On the book page press Make a comic, then Plan a storyboard", false],
    ["Press Approve storyboard, then press Set up drawing to draw it as manga (needs Codex or an OpenAI key)", false],
  ];
  return (
    <section className="card start-steps" aria-label="How to turn a book into a comic">
      <h2 className="block-title">How to turn a book into a comic</h2>
      <ol>
        {steps.map(([text, done]) => (
          <li key={text} className={done ? "done" : ""}>
            {text}
            {done && <Check size={14} aria-label="done" />}
          </li>
        ))}
      </ol>
      <div className="row">
        {!have.ai ? (
          <button className="btn primary" onClick={onSetUpAi}>
            Set up AI
          </button>
        ) : (
          books === 0 && (
            <button className="btn primary" onClick={onAdd}>
              Add a book
            </button>
          )
        )}
        <button className="btn ghost" onClick={() => (localStorage.setItem(HIDDEN, "1"), setHidden(true))}>
          Hide this
        </button>
      </div>
    </section>
  );
}
