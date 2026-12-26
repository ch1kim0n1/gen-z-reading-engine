import { ArrowRight, BookOpen, ChevronDown, Clapperboard, GraduationCap, Landmark, NotebookPen, Orbit, Radio, Rocket, Telescope, type LucideIcon } from "lucide-react";
import { lazy, Suspense, useCallback, useEffect, useRef, useState } from "react";
import { coverHue } from "./App";
import { api, bookHue, errorText, type LandmarkItem, type LandmarkKind, type LessonSpot, type PlanetConnection, type PlanetDetail } from "./api";
import { MASTERY_LABEL, masteryWhy } from "./Lesson";
import { RELATIONS, relationText } from "./planet/links";
import { LANDMARK_INFO, STAGE_NAME } from "./planet/names";
import type { Turn } from "./planet/PlanetCanvas";
import type { Target } from "./planet/scene";
import "./planet/planet.css";

/*
 * One concept as a world (ADR 0029). The page beside the world shows and opens
 * everything on it, so nothing here needs the 3D view. Opening or turning a
 * world writes nothing and asks no AI.
 */

// Three.js loads with the first world, not with the app.
const PlanetCanvas = lazy(() => import("./planet/PlanetCanvas"));

const ICONS: Record<LandmarkKind, LucideIcon> = { library: Landmark, observatory: Telescope, training: GraduationCap, theater: Clapperboard, broadcast: Radio, archive: NotebookPen };
const FIRST_LINKS = 5;
/** What was open on each world, for coming back from a lesson. */
const chosen = new Map<string, Target | null>();

export function PlanetView({
  bookId,
  chapter,
  concept,
  onBack,
  onLesson,
  onRead,
  onReview,
  onNotebook,
  onTravel,
}: {
  bookId: string;
  chapter: number;
  concept: number;
  onBack: () => void;
  onLesson: (at: { id: string; chapter: number; concept: number; readFirst?: boolean; spot?: LessonSpot }) => void;
  onRead: (page?: number, find?: string) => void;
  onReview: () => void;
  onNotebook: () => void;
  onTravel: (c: PlanetConnection) => void;
}) {
  const id = `${bookId}/${chapter}.${concept}`;
  const [detail, setDetail] = useState<PlanetDetail | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [hue, setHue] = useState<number | null>(null);
  const [picked, setPicked] = useState<Target | null>(() => chosen.get(id) ?? null);
  const [allLinks, setAllLinks] = useState(false);
  const world = useRef<Turn>(null);
  const page = useRef<HTMLDivElement>(null);

  // Only the newest answer counts: a slow one may belong to a world already left.
  const asked = useRef(0);
  const load = useCallback(() => {
    const mine = ++asked.current;
    api.planetDetail(bookId, chapter, concept).then(
      (d) => {
        if (mine !== asked.current) return;
        setDetail(d);
        setProblem(null);
        // Coming back to a connection that is not among the first ones.
        const was = chosen.get(id);
        if (was && "world" in was && d.connections.findIndex((c) => c.id === was.world) >= FIRST_LINKS) setAllLinks(true);
        coverHue(bookId).then((h) => mine === asked.current && setHue(h ?? bookHue(d.book_title)), () => mine === asked.current && setHue(bookHue(d.book_title)));
      },
      (e) => mine === asked.current && setProblem(errorText(e)),
    );
  }, [id, bookId, chapter, concept]);
  useEffect(() => {
    load();
    const again = ["settings-closed", "history-deleted"];
    again.forEach((e) => window.addEventListener(e, load));
    return () => {
      asked.current++;
      again.forEach((e) => window.removeEventListener(e, load));
    };
  }, [load]);
  useEffect(() => void chosen.set(id, picked), [id, picked]);

  const back = useRef(onBack);
  back.current = onBack;
  useEffect(() => {
    const esc = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement | null;
      if (e.key !== "Escape" || e.defaultPrevented || document.querySelector(".modal, [role=dialog]") || t?.tagName === "SELECT") return;
      e.preventDefault();
      if (!picked) return back.current();
      // The row that was open keeps the focus.
      const row = page.current?.querySelector<HTMLElement>('.planet-row > button[aria-expanded="true"]');
      setPicked(null);
      row?.focus();
    };
    window.addEventListener("keydown", esc);
    return () => window.removeEventListener("keydown", esc);
  }, [picked]);

  // Selected on the world: show its row. Selected in the list: turn the world.
  const fromWorld = (t: Target | null) => {
    setPicked(t);
    if (t) requestAnimationFrame(() => page.current?.querySelector('.planet-row > button[aria-expanded="true"]')?.scrollIntoView({ block: "nearest" }));
  };
  const fromList = (t: Target) => {
    const same = picked && JSON.stringify(picked) === JSON.stringify(t);
    setPicked(same ? null : t);
    if (!same) world.current?.select(t);
  };

  if (problem)
    return (
      <div className="empty" role="alert">
        <h2>This world can't be opened</h2>
        <p>{problem}</p>
        <button className="btn primary" onClick={onBack}>
          Go back
        </button>
      </div>
    );
  if (!detail)
    return (
      <div className="reader-loading" role="status">
        Reading what you saved about this concept…
      </div>
    );

  const lesson = (spot?: LessonSpot) => onLesson({ id: bookId, chapter, concept, readFirst: detail.read_first ?? undefined, spot });
  const open = (o: LandmarkItem["open"]) => {
    if (o.to === "lesson") lesson();
    else if (o.to === "block") lesson({ block: o.block });
    else if (o.to === "section") lesson({ section: o.section });
    else if (o.to === "page") onRead(o.page, o.find ?? undefined);
    else if (o.to === "review") onReview();
    else onNotebook();
  };
  const hasLesson = detail.read_first !== null;
  const links = allLinks ? detail.connections : detail.connections.slice(0, FIRST_LINKS);

  return (
    <div className="planet-view" ref={page}>
      <div className="planet-world">
        <div className="planet-top">
          <button className="btn" onClick={onBack}>
            <Orbit size={14} /> Back
          </button>
          <p>
            {detail.book_title} <span aria-hidden>/</span> {detail.chapter_title || `Chapter ${chapter + 1}`}
          </p>
        </div>
        <Suspense fallback={<div className="planet-stage" />}>
          {hue !== null && <PlanetCanvas ref={world} detail={detail} hue={hue} picked={picked} onPick={fromWorld} />}
        </Suspense>
      </div>

      <section className="planet-side" aria-label="About this world">
        <header>
          <div className="eyebrow">{STAGE_NAME[detail.stage]}</div>
          <h2>{detail.title}</h2>
          <ul className="planet-state" aria-label="Your progress">
            <li className={detail.mastery === "demonstrated" ? "good" : ""}>{MASTERY_LABEL[detail.mastery]}</li>
            <li>{detail.completed ? "Lesson complete" : "Lesson not complete"}</li>
            {detail.review_suggested && <li className="due">Review suggested</li>}
          </ul>
          <p className="planet-rests">Based on: {masteryWhy(detail.evidence)}.</p>
          <p>{detail.why}</p>
          {detail.remapped && <p className="planet-note">This chapter was mapped again, and this place held another concept before. What you saved about that one isn't counted here.</p>}
          {!detail.source_available && <p className="planet-note">The original file was removed from your library. What you made from it is still here. Add the same file again to get it back.</p>}
          <div className="planet-actions">
            <button className="btn primary" onClick={() => lesson()}>
              {hasLesson ? "Open lesson" : "Start the lesson"} <ArrowRight size={14} />
            </button>
            {detail.review_suggested && (
              <button className="btn" onClick={() => lesson({ section: "check" })}>
                Review
              </button>
            )}
            {detail.text_available && (
              <button className="btn" onClick={() => onRead()}>
                <BookOpen size={14} /> Read original
              </button>
            )}
          </div>
          {!hasLesson && <p className="planet-rests">Your AI writes the lesson when you start it.</p>}
        </header>

        <h3 id="planet-landmarks">Landmarks</h3>
        <ul className="planet-list" aria-labelledby="planet-landmarks">
          {detail.inventory.map((i) => {
            const info = LANDMARK_INFO[i.landmark];
            const Icon = ICONS[i.landmark];
            const on = !!picked && "landmark" in picked && picked.landmark === i.landmark;
            return (
              <li key={i.landmark} className={`planet-row ${i.populated ? "" : "bare"}`}>
                <button aria-expanded={on} onClick={() => fromList({ landmark: i.landmark })}>
                  <Icon size={16} aria-hidden />
                  <span>
                    <strong>{info.name}</strong>
                    <span className="muted">{i.count ? `${i.count} saved` : i.items.length ? "Nothing current" : "Empty"}</span>
                  </span>
                  <ChevronDown size={14} aria-hidden />
                </button>
                {on && (
                  <div className="planet-items">
                    <p className="muted">{i.items.length ? info.holds : info.empty}</p>
                    {i.items.map((item, n) => (
                      <button key={n} className={`planet-item ${item.aside ? "aside" : ""}`} aria-label={item.kind === item.label ? item.label : `${item.label}, ${item.kind}`} onClick={() => open(item.open)}>
                        <span>{item.label}</span>
                        {item.kind !== item.label && <span className="muted">{item.kind}</span>}
                      </button>
                    ))}
                    {(i.has_more || !i.items.length) && (
                      <button className="btn" onClick={() => lesson(i.landmark === "theater" && hasLesson ? { section: "comic" } : undefined)}>
                        {i.has_more ? "See all in the lesson" : hasLesson ? info.action : "Start the lesson"}
                      </button>
                    )}
                  </div>
                )}
              </li>
            );
          })}
        </ul>

        <h3 id="planet-links">Related worlds</h3>
        {detail.connections.length === 0 ? (
          <p className="muted">No stored connections yet. Find connections in the Galaxy, or compare books in Across your books.</p>
        ) : (
          <ul className="planet-list" aria-labelledby="planet-links">
            {links.map((c) => {
              const on = !!picked && "world" in picked && picked.world === c.id;
              const r = RELATIONS[c.relation];
              return (
                <li key={c.id} className="planet-row">
                  <button aria-expanded={on} onClick={() => fromList({ world: c.id })}>
                    <i className={`planet-line ${r.line}`} style={{ borderColor: r.color }} aria-hidden />
                    <span>
                      <strong>{relationText(c)}</strong>
                      <span className="muted">
                        {r.name} · {c.book_id === bookId ? `chapter ${c.chapter + 1}` : `${c.book_title}, chapter ${c.chapter + 1}`}
                      </span>
                    </span>
                    <ChevronDown size={14} aria-hidden />
                  </button>
                  {on && (
                    <div className="planet-items">
                      {c.why && <p>{c.why}</p>}
                      <p className="muted">{c.by === "you" ? "You added this." : c.by === "words" ? "Only the words match. Nobody checked the meaning." : "Found by the AI."}</p>
                      <div className="planet-actions">
                        <button className="btn primary" onClick={() => onTravel(c)}>
                          <Rocket size={13} /> Travel to planet
                        </button>
                        <button className="btn" onClick={() => onLesson({ id: c.book_id, chapter: c.chapter, concept: c.concept })}>
                          Open lesson
                        </button>
                      </div>
                    </div>
                  )}
                </li>
              );
            })}
          </ul>
        )}
        {detail.connections.length > FIRST_LINKS && (
          <button className="btn" onClick={() => setAllLinks(!allLinks)}>
            {allLinks ? "Show fewer" : detail.connection_count > detail.connections.length ? `See ${detail.connections.length} of ${detail.connection_count} connections` : `See all ${detail.connection_count} connections`}
          </button>
        )}
      </section>
    </div>
  );
}
