import { useRef, useState } from "react";
import * as Dialog from "@radix-ui/react-dialog";
import { BookOpen, Check, TriangleAlert } from "lucide-react";

const OPTIONS = ["Ready to attack", "Unable to attack", "Far away"];
const CORRECT = 1;

/** A short saved lesson from The Art of War, with no AI or network request. */
export default function SampleLesson({ onClose }: { onClose: () => void }) {
  const heading = useRef<HTMLHeadingElement>(null);
  const [source, setSource] = useState(false);
  const [picked, setPicked] = useState<number | null>(null);
  return (
    <Dialog.Root open onOpenChange={(open) => !open && onClose()}>
      <Dialog.Portal>
        <Dialog.Overlay className="overlay">
          <Dialog.Content
            className="modal sample"
            aria-describedby={undefined}
            onOpenAutoFocus={(e) => (e.preventDefault(), heading.current?.focus())}
          >
            <div className="sample-top">
              <span className="badge accent">Sample lesson</span>
              <button className="btn ghost icon-btn" aria-label="Close sample lesson" onClick={onClose}>
                ×
              </button>
            </div>
            <p className="guide-count">The Art of War, Chapter I</p>
            <Dialog.Title ref={heading} tabIndex={-1}>Deception shapes what the enemy sees</Dialog.Title>
            <p>
              This is a short saved sample lesson. It needs no AI model or key, and it makes no network request.
            </p>
            <p>
              Sun Tzu treats war as a matter of planning, not only strength. He also says that what an opponent believes
              is part of the plan. A capable army chooses what to show and what to hide.
            </p>
            <figure className="qa-quote">
              <blockquote>All warfare is based on deception.</blockquote>
              <footer>
                <button className="badge link" onClick={() => setSource((open) => !open)}>
                  <BookOpen size={11} /> {source ? "Hide source" : "Open source"}
                </button>
              </footer>
            </figure>
            {source && (
              <div className="sample-source" role="region" aria-label="Source passage">
                <p><strong>18.</strong> All warfare is based on deception.</p>
                <p>
                  <strong>19.</strong> Hence, when able to attack, we must seem unable; when using our forces, we must
                  seem inactive; when we are near, we must make the enemy believe we are far away; when far away, we must
                  make him believe we are near.
                </p>
                <p className="muted">The Art of War, Chapter I, paragraphs 18 and 19. Lionel Giles translation (1910), public domain.</p>
              </div>
            )}
            <section className="sample-question">
              <h3>Check yourself</h3>
              <p>When able to attack, what does Sun Tzu say an army should seem?</p>
              <div className="sample-options">
                {OPTIONS.map((option, i) => (
                  <button
                    key={option}
                    className={`btn ${picked === i ? "primary" : ""}`}
                    aria-pressed={picked === i}
                    onClick={() => setPicked(i)}
                  >
                    {option}
                  </button>
                ))}
              </div>
              {picked !== null && (
                <p className={`sample-feedback ${picked === CORRECT ? "good" : "bad"}`} role="status">
                  {picked === CORRECT ? (
                    <><Check size={13} /> Right. Paragraph 19 says: when able to attack, we must seem unable.</>
                  ) : (
                    <><TriangleAlert size={13} /> Not quite. Paragraph 19 says: when able to attack, we must seem unable. Try again or open the source.</>
                  )}
                </p>
              )}
            </section>
            <div className="modal-actions">
              <button className="btn primary" onClick={onClose}>Back to the guide</button>
            </div>
          </Dialog.Content>
        </Dialog.Overlay>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
