// Answers to "where is that?", one press away from every screen.
import * as Dialog from "@radix-ui/react-dialog";
import { X } from "lucide-react";

const ANSWERS: [string, string[]][] = [
  ["Start from nothing", ["Press Settings, then AI provider, and connect an AI.", "Press Library, then Add a book, and pick a PDF or EPUB."]],
  ["Get lessons from a book", ["Open the book from your Library.", "Pick a chapter on the left.", "Press Map the concepts, then click a concept."]],
  ["Turn a book into a comic", ["Open the book and pick a chapter that has concepts.", "Press Make a comic, then Plan a storyboard.", "Press Approve storyboard. The simple figures are only a draft."]],
  ["Draw the comic as manga", ["On the concept's comic card, press Set up drawing.", "Press Connect Codex, or choose OpenAI API key, paste your key and set a spending limit above 0.", "Close Settings and press Draw with.", "Drawn pages also collect on the book's page and in your Library."]],
  ["Listen to a book", ["Open the book and press Audiobook.", "Pick a voice, then make a chapter or the whole book."]],
  ["Plan what to learn", ["Map a few chapters first.", "Press Paths, say what you want to be able to do and press Build path."]],
  ["Compare books", ["Add two books and map a chapter in each.", "Press Library, then Explore, then Across books, then Find shared ideas."]],
  ["Keep notes", ["Select text while you read, then press Highlight.", "Press Notebook to see highlights and write notes."]],
  ["Back up your library", ["Press Settings, then Backups."]],
];

export default function HowDoI({ onClose }: { onClose: () => void }) {
  return (
    <Dialog.Root open onOpenChange={(o) => !o && onClose()}>
      <Dialog.Portal>
        <Dialog.Overlay className="overlay">
          <Dialog.Content className="modal how-do-i" aria-describedby={undefined}>
            <Dialog.Title asChild>
              <h2>How do I…</h2>
            </Dialog.Title>
            <Dialog.Close className="sheet-close" aria-label="Close">
              <X size={16} />
            </Dialog.Close>
            {ANSWERS.map(([question, steps]) => (
              <details key={question} name="how">
                <summary>{question}</summary>
                <ol>
                  {steps.map((s) => (
                    <li key={s}>{s}</li>
                  ))}
                </ol>
              </details>
            ))}
          </Dialog.Content>
        </Dialog.Overlay>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
