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
