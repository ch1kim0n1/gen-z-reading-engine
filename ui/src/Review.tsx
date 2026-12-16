import { CheckCheck } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { api, type ReviewQueue } from "./api";
import { Quiz, QuizMemory } from "./Lesson";

/**
 * Spaced review: quiz questions missed on the first try come back after
 * 1, 3, 7, 21 and 60 days. A miss starts the question over at one day.
 */
export function Review({ onDone, fail }: { onDone: () => void; fail: (e: unknown) => void }) {
  const [queue, setQueue] = useState<ReviewQueue | null>(null);
  const [i, setI] = useState(0);
  const [solved, setSolved] = useState(false);
  const [right, setRight] = useState(0);
  const answered = useRef(new Set<number>());

  useEffect(() => {
    api.reviewDue().then(setQueue, fail);
  }, [fail]);

  const card = queue?.cards[i];
  const memory = useMemo(
    () => ({
      picks: () => [],
      pick: (_q: string, option: number, answer: number) => {
        if (option === answer) setSolved(true);
        if (!card || answered.current.has(i)) return;
        // Only the first pick counts for the schedule.
        answered.current.add(i);
        if (option === answer) setRight((r) => r + 1);
        api
          .reviewAnswer(card.book_id, card.chapter, card.concept, card.question, option === answer)
          .catch(fail);
      },
    }),
    [card, i, fail],
  );

  if (!queue) return null;
  if (!card) {
    return (
      <div className="page review-page">
        <div className="empty glass">
          <div className="icon" aria-hidden>
            <CheckCheck size={36} />
          </div>
          <h2>All caught up</h2>
          <p>
            {queue.cards.length > 0
              ? `${right} of ${queue.cards.length} right on the first try. `
              : "Nothing to review right now. "}
            {queue.upcoming > 0
              ? `${queue.upcoming} question${queue.upcoming === 1 ? "" : "s"} will come back over the next days.`
              : "Questions you miss in lessons will come back here."}
          </p>
          <button className="btn primary" onClick={onDone}>
            Back to the library
          </button>
        </div>
      </div>
    );
  }
  return (
    <div className="page review-page">
      <div className="hero">
        <span className="eyebrow">
          Review · {i + 1} of {queue.cards.length}
        </span>
        <h1>From {card.book_title}</h1>
        <p>{card.concept_title}</p>
      </div>
      <QuizMemory.Provider value={memory}>
        <Quiz
          key={i}
          question={card.question}
          options={card.options}
          answer={card.answer}
          explanation={card.explanation}
        />
      </QuizMemory.Provider>
      <div className="row review-next">
        <button
          className={`btn ${solved ? "primary" : "ghost"}`}
          onClick={() => {
            setSolved(false);
            setI(i + 1);
          }}
        >
          {solved ? "Next question" : "Skip for now"}
        </button>
      </div>
    </div>
  );
}
