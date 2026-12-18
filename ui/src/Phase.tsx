import type { Mastery } from "./api";
import { MASTERY_LABEL } from "./Lesson";

/* Mastery as a moon phase (Night Chart): a state reading, like a Harvey ball, never a
   score. New moon = not started, full = demonstrated, waning half = worth a review.
   Always shown with its word, so color and shape are never the only signal. */

const LIT: Record<Mastery, number> = { unseen: 0, explored: 0.25, developing: 0.5, demonstrated: 1, review_suggested: 0.5 };

export function Phase({ mastery, label = true, size = 14 }: { mastery: Mastery; label?: boolean; size?: number }) {
  const f = LIT[mastery];
  const r = 6;
  // Lit part: the right half-disc, closed by the terminator, an ellipse of x-radius r*|1-2f|.
  const rx = r * Math.abs(1 - 2 * f);
  const lit = f >= 1 ? null : `M0 ${-r} A${r} ${r} 0 0 1 0 ${r} A${rx} ${r} 0 0 ${f < 0.5 ? 0 : 1} 0 ${-r}Z`;
  return (
    <span className={`phase ${mastery}`}>
      <svg width={size} height={size} viewBox="-7.5 -7.5 15 15" aria-hidden>
        <circle r={r} className="phase-disc" />
        {f > 0 &&
          (lit ? <path d={lit} className="phase-lit" transform={mastery === "review_suggested" ? "scale(-1 1)" : undefined} /> : <circle r={r} className="phase-lit" />)}
      </svg>
      {label ? MASTERY_LABEL[mastery] : <span className="sr-only">{MASTERY_LABEL[mastery]}</span>}
    </span>
  );
}
