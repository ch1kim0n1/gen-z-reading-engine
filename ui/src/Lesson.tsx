import { play } from "./sound";
import { Balance, Describe, Dial, Equation, Plot, Scene } from "./Figures";
import {
  ArrowRight,
  ArrowUp,
  ArrowDown,
  EyeOff,
  CornerDownRight,
  BookOpen,
  History,
  PenLine,
  Check,
  ChevronLeft,
  ChevronRight,
  CircleDashed,
  CircleHelp,
  Plus,
  Copy,
  Highlighter,
  StickyNote,
  Trash2,
  Lightbulb,
  MessageCircle,
  PanelRightClose,
  Maximize2,
  MoreHorizontal,
  Minimize2,
  RefreshCw,
  Sparkles,
  TriangleAlert,
  Volume2,
  Square,
  Mic,
  Loader2,
  Filter,
  ZoomIn,
  ZoomOut,
  Keyboard,
  Focus,
  Download,
  Languages,
  ImagePlus,
  Film,
  Presentation,
} from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { PlayControls, SpokenItem, usePlayer } from "./Play";
import { lessonKey, walkOrder } from "./steps";
import { LessonPicture } from "./Illustration";
import { LessonVideos } from "./Videos";
import { NarrationPanel, useSpokenPart } from "./Narration";
import { player as narrator } from "./player";
import { record, say, voicePrefs } from "./voice";
import {
  createContext,
  type ReactNode,
  type SyntheticEvent,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import {
  api,
  type Evidence,
  errorText,
  pageWord,
  quizStatus,
  REWRITABLE,
  type ExplainRecord,
  type ConceptEvidence,
  type Graded,
  type Arm,
  type Mastery,
  type MasteryView,
  type RubricQuestion,
  type Highlight,
  useProgress,
  changeLabel,
  type BookFormat,
  type QaRecord,
  type Block,
  type ChapterPlan,
  type DiagramEdge,
  type DiagramNode,
  type TimelineEvent,
  type ScenarioChoice,
  type ScenarioStep,
  type Lesson,
  type SourcePage,
} from "./api";
import { ComfortButton, Pop } from "./Comfort";
import { ComicSection } from "./Comic";
import { ExportPart, HiddenParts, exportApi, partPage } from "./Parts";
import { PresentView, TRANSLATABLE, TranslatePart } from "./Present";
import type { ExportRights } from "./api";
import { marked } from "./Reader";
import { Tip } from "./Tip";
import { Thinking } from "./App";

/** "page" or "section" for the current book, for every page link. */
const Unit = createContext("page");
const Cap = (w: string) => w[0].toUpperCase() + w.slice(1);

/** A question for the chat; `send` asks it right away. */
type ChatSeed = {
  text: string;
  send?: boolean;
  phrase?: string;
  after?: number;
};

/** Wraps lesson text so the learner's annotations show as marks. */
const Marks = createContext<(text: string) => ReactNode>((t) => t);

/** Saved quiz picks for this lesson, and a way to record a new pick. */
/** Explain a wrong quiz pick: returns the likely misunderstanding. Absent outside lessons. */
const Diagnose = createContext<((question: string, picked: number) => Promise<string>) | null>(null);

const SHAPE_WORDS: Record<string, string> = {
  argument: "the author's argument",
  quantity: "the numbers",
  process: "the steps",
  trade_off: "a trade-off",
  spectrum: "a range from little to a lot",
  story: "the story",
};

export const QuizMemory = createContext<{
  picks: (question: string) => number[];
  pick: (question: string, option: number, answer: number) => void;
  /** A scenario played to an end: the choices taken and whether all were best. */
  played?: (situation: string, path: string[], best: boolean) => void;
}>({ picks: () => [], pick: () => {} });

/** Focus mode outlives one lesson: the next concept mounts a new LessonView. */
let focusOn = false;

const SHORTCUTS: [string, string][] = [
  ["] or Alt →", "Next concept"],
  ["[ or Alt ←", "Previous concept"],
  ["F", "Focus mode on or off"],
  ["P", "Present the lesson, one part per slide"],
  ["Esc", "Leave focus mode or close this list"],
  ["?", "Show or hide this list"],
  ["Tab", "Move between controls"],
  ["← →", "Step through steps and timelines, follow a flowchart's arrows"],
  ["Space", "Press the focused button, such as Play"],
];

/** Objectives are often saved as "The learner will be able to explain ...", under a heading that already says it. */
const goal = (text: string) => Cap(text.replace(/^(the (learner|reader|student)s? (will be able to|can|will)|you (will be able to|can|will)) (?=\S)/i, ""));

export function LessonView({
  bookId,
  format: given,
  chapter,
  concept,
  onNext,
  onBack,
  onRead,
  onFullLesson,
  readFirst = false,
  fail,
}: {
  bookId: string;
  format?: BookFormat;
  chapter: number;
  concept: number;
  /** The short lesson for someone who has just read the pages. */
  readFirst?: boolean;
  /** Switch from the after-reading lesson to the full one. */
  onFullLesson: () => void;
  onNext: (concept: number) => void;
  onBack: () => void;
  /** Manual reading of the pages this concept comes from. */
  onRead: () => void;
  fail: (e: unknown) => void;
}) {
  // Not every way into a lesson knows the book's format; badges name pages or sections by it.
  const [format, setFormat] = useState(given);
  useEffect(() => {
    if (!given) api.outline(bookId).then((o) => setFormat(o.format), () => {});
  }, [bookId, given]);
  const [learnt, updateProgress] = useProgress(bookId);
  const finish = useRef<HTMLElement>(null);
  const doneKey = `${chapter}/${concept}`;
  const [lesson, setLesson] = useState<Lesson | null>(null);
  // The lesson's side in the opt-in adaptive vs standard comparison (M05).
  const [arm, setArm] = useState<Arm | null>(null);
  useEffect(() => {
    if (lesson) api.conceptMastery(bookId, chapter, concept).then((v) => setArm(v.arm ?? null), () => {});
  }, [lesson, bookId, chapter, concept]);
  // Index of the block being rewritten simpler or deeper.
  const [rewriting, setRewriting] = useState<number | null>(null);
  const rewrite = (index: number, deeper: boolean) => {
    setRewriting(index);
    api
      .rewriteBlock(bookId, chapter, concept, index, deeper, readFirst)
      .then(setLesson, fail)
      .finally(() => setRewriting(null));
  };
  // V05: write a new part of the same kind in place; the old one stays in the earlier versions.
  const regenerate = (index: number) => {
    setRewriting(index);
    (setExporting(null), setTranslating(null));
    api
      .regenerateLessonPart(bookId, chapter, concept, index, readFirst)
      .then((l) => (setLesson(l), setShowHistory(false), setPartNote("Part regenerated. The old one is under More, Earlier versions.")), fail)
      .finally(() => setRewriting(null));
  };
  // A screen-reader note for part changes that move or remove the focused button.
  const [partNote, setPartNote] = useState("");
  const hidePart = (index: number) =>
    api.hideLessonPart(bookId, chapter, concept, index, readFirst).then(
      (l) => (setLesson(l), setShowHistory(false), (setExporting(null), setTranslating(null)), setPartNote("Part hidden. Show it again from Hidden parts.")),
      fail,
    );
  const showPart = (hidden: number) =>
    api.showLessonPart(bookId, chapter, concept, hidden, readFirst).then(
      (l) => (setLesson(l), setShowHistory(false), (setExporting(null), setTranslating(null)), setPartNote("Part shown again.")),
      fail,
    );
  const exporter = exportApi(bookId, chapter, concept, readFirst);
  const [exporting, setExporting] = useState<{ index: number; rights: ExportRights } | null>(null);
  // V06: the part whose translation panel is open, and the presentation.
  const [translating, setTranslating] = useState<number | null>(null);
  const [presenting, setPresenting] = useState(false);
  const startExport = (index: number) => exporter.preview(index).then((rights) => setExporting({ index, rights }), fail);
  // The claim being corrected, and the draft.
  const [correcting, setCorrecting] = useState<{ index: number; text: string } | null>(null);
  const [showHistory, setShowHistory] = useState(false);
  // Depth for the next regeneration; empty uses the profile.
  const [depth, setDepth] = useState("");
  const diagnoseWrong = (question: string, picked: number) =>
    api.diagnose(bookId, chapter, concept, question, picked, readFirst).then((d) => {
      setLesson(d.lesson);
      return d.misunderstanding;
    });
  const editPart = (index: number, op: "up" | "down" | "remove") =>
    api.editLessonBlock(bookId, chapter, concept, index, op, readFirst).then((l) => (setLesson(l), setShowHistory(false), (setExporting(null), setTranslating(null))), fail);
  const saveCorrection = () => {
    if (!correcting) return;
    api
      .correctClaim(bookId, chapter, concept, correcting.index, correcting.text, readFirst)
      .then((l) => (setLesson(l), setCorrecting(null), setShowHistory(false)), fail);
  };
  const [plan, setPlan] = useState<ChapterPlan | null>(null);
  const [failed, setFailed] = useState(false);
  const [source, setSource] = useState<SourcePage[] | null>(null);
  const [showSource, setShowSource] = useState(false);
  // The chat panel remembers whether the learner keeps it open.
  const [showChat, setShowChatState] = useState(
    () => localStorage.getItem("askOpen") === "1",
  );
  // A question to put in the chat box, e.g. from a highlight.
  // A question for the chat box. With `send`, it is asked right away ("I don't get it").
  const [chatSeed, setChatSeed] = useState<ChatSeed | null>(null);
  const dontGet = (phrase: string, after: number) => {
    setChatSeed({
      text: `I don't get this part: "${phrase}". Can you explain it in simpler words?`,
      send: true,
      phrase,
      after,
    });
    setShowChat(true);
  };
  const amend = (
    question: string,
    phrase: string | null,
    after: number | null,
  ) =>
    api
      .amendLesson(
        bookId,
        chapter,
        concept,
        question,
        phrase,
        after ?? lesson?.blocks.length ?? 0,
        readFirst,
      )
      .then(setLesson);
  const askAbout = (passage: string) => {
    setChatSeed({ text: `What does the author mean here: "${passage}"?` });
    setShowChat(true);
  };
  // The learner's annotations on this lesson's text.
  const [notes, setNotes] = useState<Highlight[]>([]);
  // The selected text, and the lesson block it sits in.
  const [selection, setSelection] = useState<{
    text: string;
    x: number;
    y: number;
    block: number;
  } | null>(null);
  // A phrase being explained deeper, and the block it goes after.
  const [deepening, setDeepening] = useState<{
    phrase: string;
    after: number;
  } | null>(null);
  const goDeeper = () => {
    if (!selection) return;
    const job = { phrase: selection.text, after: selection.block };
    setDeepening(job);
    window.getSelection()?.removeAllRanges();
    setSelection(null);
    api
      .expandPhrase(bookId, chapter, concept, job.phrase, job.after, readFirst)
      .then(setLesson, fail)
      .finally(() => setDeepening(null));
  };
  // An annotation (or a new one from the selection) whose note is open.
  const [open, setOpen] = useState<{
    h: Highlight | null;
    text: string;
    x: number;
    y: number;
  } | null>(null);
  const [noteText, setNoteText] = useState("");
  useEffect(() => {
    api.highlights(bookId).then(
      (all) =>
        setNotes(
          all.filter(
            (h) => h.lesson?.[0] === chapter && h.lesson?.[1] === concept,
          ),
        ),
      () => {},
    );
  }, [bookId, chapter, concept]);
  const select = (e: SyntheticEvent) => {
    if ((e.target as HTMLElement).closest("textarea, input, button")) return;
    const sel = window.getSelection();
    const text = sel?.toString().trim() ?? "";
    if (!sel || sel.rangeCount === 0 || text.length < 3)
      return setSelection(null);
    const r = sel.getRangeAt(0).getBoundingClientRect();
    const at =
      sel.anchorNode?.parentElement?.closest<HTMLElement>("[data-block]");
    setSelection({
      text,
      x: r.left + r.width / 2,
      y: r.top,
      block: Number(at?.dataset.block ?? 0),
    });
  };
  const annotate = async (text: string, note = "") => {
    try {
      const h = await api.annotateLesson(bookId, chapter, concept, text, note);
      setNotes((all) => [...all, h]);
    } catch (e) {
      fail(e);
    }
    window.getSelection()?.removeAllRanges();
    setSelection(null);
  };
  const startNote = () => {
    if (!selection) return;
    setNoteText("");
    setOpen({
      h: null,
      text: selection.text,
      x: selection.x,
      y: selection.y + 24,
    });
    setSelection(null);
  };
  const pickNote = (h: Highlight, el: HTMLElement) => {
    const r = el.getBoundingClientRect();
    setNoteText(h.note);
    setOpen({ h, text: h.text, x: r.left + r.width / 2, y: r.bottom });
  };
  const saveNote = async () => {
    if (!open) return;
    if (!open.h) await annotate(open.text, noteText);
    else if (noteText.trim() !== open.h.note)
      setNotes(
        lessonOnly(
          await api
            .setHighlightNote(bookId, open.h.id, noteText)
            .catch((e) => (fail(e), notes)),
        ),
      );
    setOpen(null);
  };
  const removeNote = async () => {
    if (open?.h)
      setNotes(
        lessonOnly(
          await api
            .deleteHighlight(bookId, open.h.id)
            .catch((e) => (fail(e), notes)),
        ),
      );
    setOpen(null);
  };
  const lessonOnly = (all: Highlight[]) =>
    all.filter((h) => h.lesson?.[0] === chapter && h.lesson?.[1] === concept);
  const mark = (text: string) => marked(text, notes, pickNote);
  const setShowChat = (open: boolean) => {
    localStorage.setItem("askOpen", open ? "1" : "0");
    setShowChatState(open);
  };
  const [focusPage, setFocusPage] = useState<number | null>(null);
  const [focusText, setFocusText] = useState<string | null>(null);
  const [progress, setProgress] = useState(0);
  const scroller = useRef<HTMLDivElement>(null);
  // The part to scroll back to when the lesson opens (resume).
  const resumeAt = useRef<number | null>(null);
  // The lesson is on screen once both it and the saved progress are loaded.
  const shown = lesson !== null && learnt !== null ? lesson : null;
  // Test path (ADR 0021): a lesson on screen, and the cited place in the book open.
  const onScreen = shown !== null;
  // Once per concept this page shows, not again after a rebuild or reload.
  const noted = useRef("");
  useEffect(() => {
    if (onScreen && noted.current !== doneKey) {
      noted.current = doneKey;
      api.note("lesson");
    }
  }, [onScreen, doneKey]);

  const load = (regenerate: boolean) => {
    setLesson(null);
    setFailed(false);
    api
      .lesson(bookId, chapter, concept, regenerate, readFirst, regenerate && depth ? depth : null)
      .then(setLesson, (e) => {
        setFailed(true);
        fail(e);
      });
  };
  useEffect(() => {
    load(false);
    api.chapterPlan(bookId, chapter).then(setPlan, () => {});
    updateProgress((p) => {
      const same = p.last?.chapter === chapter && p.last?.concept === concept;
      resumeAt.current = same ? (p.last?.block ?? null) : null;
      return { ...p, last: same ? p.last : { chapter, concept } };
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [bookId, chapter, concept]);

  // While this lesson is read, prepare the next one in the background. The
  // backend shares the request if the learner clicks Next before it's done.
  const nextConcept =
    plan && concept + 1 < plan.concepts.length ? concept + 1 : null;
  useEffect(() => {
    if (lesson && nextConcept !== null)
      api.lesson(bookId, chapter, nextConcept).catch(() => {});
  }, [lesson, nextConcept, bookId, chapter]);

  // Reaching the end of the lesson marks the concept done.
  const learntNow = useRef(learnt);
  learntNow.current = learnt;
  const counted = useRef(new Set<string>());
  useEffect(() => {
    const el = finish.current;
    const root = scroller.current;
    if (!el || !root || !shown) return;
    const io = new IntersectionObserver(
      ([e]) => {
        if (!e.isIntersecting) return;
        // Counted once, the first time it is read to the end.
        const before = learntNow.current;
        if (before && !before.done.includes(doneKey) && !counted.current.has(doneKey)) {
          counted.current.add(doneKey);
          api.note("finished");
        }
        updateProgress((p) =>
          p.done.includes(doneKey) ? p : { ...p, done: [...p.done, doneKey] },
        );
      },
      { root, threshold: 0.4 },
    );
    io.observe(el);
    return () => io.disconnect();
  }, [shown, doneKey, updateProgress]);

  // Complete = every quiz answered and 80%+ right on the first try. Kept in
  // sync with the saved picks, so a retake or a regenerated lesson updates it.
  const status =
    shown && learnt ? quizStatus(shown.blocks, learnt.quiz, doneKey) : null;
  const read = learnt?.done.includes(doneKey) ?? false;
  const complete = read && !!status?.passed;
  useEffect(() => {
    if (!learnt || status === null) return;
    const listed = learnt.passed.includes(doneKey);
    if (complete && !listed) play("done");
    if (complete !== listed)
      updateProgress((p) => ({
        ...p,
        passed: complete
          ? [...p.passed, doneKey]
          : p.passed.filter((k) => k !== doneKey),
      }));
  }, [complete, learnt, status, doneKey, updateProgress]);

  // Retake: forget this lesson's quiz picks and remount the quizzes.
  const [round, setRound] = useState(0);
  const saveSpot = useRef<number | undefined>(undefined);
  const retake = () => {
    updateProgress((p) => ({
      ...p,
      quiz: Object.fromEntries(
        Object.entries(p.quiz).filter(([k]) => !k.startsWith(`${doneKey}/`)),
      ),
    }));
    setRound((r) => r + 1);
    scroller.current
      ?.querySelector(".quiz")
      ?.scrollIntoView({ behavior: "smooth", block: "center" });
  };
  const toFirstOpenQuiz = () =>
    scroller.current
      ?.querySelector(".quiz:not(.solved)")
      ?.scrollIntoView({ behavior: "smooth", block: "center" });

  const quizMemory = useMemo(
    () => ({
      picks: (q: string) => learnt?.quiz[`${doneKey}/${q}`] ?? [],
      pick: (q: string, option: number, answer: number) => {
        // A miss on the first try comes back later in review.
        const first = (learnt?.quiz[`${doneKey}/${q}`] ?? []).length === 0;
        if (first) api.note(option === answer ? "right" : "wrong");
        if (first && option !== answer)
          api.reviewMissed(bookId, chapter, concept, q).catch(() => {});
        updateProgress((p) => {
          const key = `${doneKey}/${q}`;
          return {
            ...p,
            quiz: { ...p.quiz, [key]: [...(p.quiz[key] ?? []), option] },
          };
        });
      },
      played: (situation: string, path: string[], best: boolean) =>
        api.scenarioPath(bookId, chapter, concept, situation, path, best).catch(() => {}),
    }),
    [learnt, doneKey, updateProgress, bookId, chapter, concept],
  );

  const [listening, setListening] = useState(false);
  const [picturing, setPicturing] = useState(false);
  const [filming, setFilming] = useState(false);
  // These panels sit under the title. The bar that opens them follows the reader down the page, so show the panel.
  const toggle = (on: boolean, set: (v: boolean) => void, panel: string) => {
    set(!on);
    if (!on) requestAnimationFrame(() => scroller.current?.querySelector(panel)?.scrollIntoView({ block: "start" }));
  };
  const spoken = useSpokenPart(bookId, chapter, concept, !!readFirst, shown);

  useEffect(() => {
    if (showSource && source && (focusPage !== null || focusText)) api.note("source");
  }, [showSource, source, focusPage, focusText]);
  const openSource = (page?: number | null, find?: string) => {
    setShowSource(true);
    setFocusPage(page ?? null);
    setFocusText(find ?? null);
    if (!source) api.chapterSource(bookId, chapter).then(setSource, fail);
  };

  // Resume at the part the learner was on.
  useEffect(() => {
    const at = resumeAt.current;
    if (!shown || !at) return;
    resumeAt.current = null;
    requestAnimationFrame(() =>
      scroller.current?.querySelector(`[data-block="${at}"]`)?.scrollIntoView({ block: "start" }),
    );
  }, [shown]);

  // Reveal blocks as they scroll into view.
  useEffect(() => {
    const root = scroller.current;
    if (!root || !shown) return;
    const io = new IntersectionObserver(
      (entries) =>
        entries.forEach(
          (e) => e.isIntersecting && e.target.classList.add("seen"),
        ),
      { root, threshold: 0.12 },
    );
    root.querySelectorAll(".block").forEach((el) => io.observe(el));
    return () => io.disconnect();
  }, [shown]);

  const onScroll = () => {
    const el = scroller.current;
    if (!el) return;
    setProgress(el.scrollTop / Math.max(1, el.scrollHeight - el.clientHeight));
    // Remember the part on screen, to resume there next time.
    clearTimeout(saveSpot.current);
    saveSpot.current = window.setTimeout(() => {
      const top = el.getBoundingClientRect().top + 80;
      const at = [...el.querySelectorAll<HTMLElement>("[data-block]")].find(
        (b) => b.getBoundingClientRect().bottom > top,
      );
      const block = at ? Number(at.dataset.block) : null;
      updateProgress((p) =>
        p.last?.chapter === chapter && p.last?.concept === concept && p.last.block !== block
          ? { ...p, last: { chapter, concept, block } }
          : p,
      );
    }, 700);
  };

  const total = plan?.concepts.length ?? 0;
  const next = concept + 1 < total ? concept + 1 : null;
  const title = plan?.concepts[concept]?.title;

  // V02: focus mode hides the app bar and side panels; the keys move between concepts.
  const [focus, setFocus] = useState(() => focusOn);
  const [keys, setKeys] = useState(false);
  useEffect(() => {
    focusOn = focus;
    document.documentElement.classList.toggle("focus-mode", focus);
    if (focus) (setShowSource(false), setShowChatState(false));
    return () => document.documentElement.classList.remove("focus-mode");
  }, [focus]);
  useEffect(() => {
    if (!keys) return;
    const back = document.activeElement as HTMLElement | null;
    document.querySelector<HTMLElement>(".keys-pop button")?.focus();
    return () => back?.focus?.();
  }, [keys]);
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement | null;
      // Leave keys to an open modal or popover (Escape closes those first); the keys list is the exception.
      if (e.defaultPrevented || document.querySelector(".modal") || (t?.closest("[role=dialog]") && !t.closest(".keys-pop"))) return;
      const field = !!t && (/^(INPUT|TEXTAREA|SELECT)$/.test(t.tagName) || t.isContentEditable);
      const act = lessonKey({ key: e.key, altKey: e.altKey, ctrlKey: e.ctrlKey, metaKey: e.metaKey, field });
      if (act === "exit" && keys) setKeys(false);
      else if (act === "exit" && focus) setFocus(false);
      else if (act === "next" && next !== null) onNext(next);
      else if (act === "prev" && concept > 0) onNext(concept - 1);
      else if (act === "help") setKeys((k) => !k);
      else if (act === "focus") setFocus((f) => !f);
      else if (act === "present" && lesson) setPresenting(true);
      else return;
      e.preventDefault();
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [next, concept, keys, focus, onNext, lesson]);

  // Wait for progress too: quizzes restore earlier answers when they mount.
  if (!lesson || !learnt) {
    return failed ? (
      <div className="thinking">
        <h3>That lesson didn't come together</h3>
        <p className="thinking-tip">
          The AI's answer couldn't be used. Trying again usually works.
        </p>
        <div className="row" style={{ display: "flex", gap: "var(--size-8)" }}>
          <button className="btn primary" onClick={() => load(true)}>
            <RefreshCw size={13} /> Try again
          </button>
          <button className="btn ghost" onClick={onBack}>
            Back to chapter
          </button>
        </div>
      </div>
    ) : (
      <Thinking
        title={
          title
            ? `Building your lesson on “${title}”…`
            : "Building your lesson…"
        }
        tip="Designing diagrams, examples and questions from the chapter. This can take a minute or two the first time; after that it opens instantly."
        onCancel={onBack}
      />
    );
  }

  return (
    <Unit.Provider value={pageWord(format)}>
      <Diagnose.Provider value={diagnoseWrong}>
      <QuizMemory.Provider value={quizMemory}>
        <Marks.Provider value={mark}>
          <div
            className={`lesson-layout ${showSource ? "with-source" : ""} ${showChat ? "with-chat" : ""}`}
            style={{
              gridTemplateColumns: [
                "1fr",
                showSource && "clamp(290px, 32vw, 400px)",
                showChat && "clamp(290px, 30vw, 380px)",
              ]
                .filter(Boolean)
                .join(" "),
            }}
          >
            <div
              className="lesson-scroll"
              ref={scroller}
              onScroll={() => (onScroll(), setSelection(null))}
            >
              <div className="lesson-bar" role="group" aria-label="Lesson">
                <span className="lesson-at">
                  Concept {concept + 1}
                  {total ? ` of ${total}` : ""}
                </span>
                <button className={`btn ghost ${showSource ? "on" : ""}`} aria-pressed={showSource} aria-label="Original text" onClick={() => (showSource ? setShowSource(false) : openSource())}>
                  <BookOpen size={14} /> <span className="bar-word">Original text</span>
                </button>
                {voicePrefs().listen && (
                  <button className={`btn ghost ${listening ? "on" : ""}`} aria-expanded={listening} aria-label="Listen" onClick={() => toggle(listening, setListening, ".narration")}>
                    <Volume2 size={14} /> <span className="bar-word">Listen</span>
                  </button>
                )}
                <ComfortButton />
                <Pop
                  name="More actions"
                  label={
                    <>
                      <MoreHorizontal size={14} /> <span className="bar-word">More</span>
                    </>
                  }
                >
                  {(close) => {
                    const act = (run: () => void) => () => (close(), run());
                    return (
                      <div className="menu">
                        <button onClick={act(onRead)}>
                          <BookOpen size={14} /> Read the pages myself
                        </button>
                        <button onClick={act(() => setPresenting(true))}>
                          <Presentation size={14} /> Present <kbd>P</kbd>
                        </button>
                        <button aria-pressed={focus} onClick={act(() => setFocus((f) => !f))}>
                          <Focus size={14} /> {focus ? "Leave focus mode" : "Focus mode"} <kbd>F</kbd>
                        </button>
                        <button onClick={act(() => setKeys(true))}>
                          <Keyboard size={14} /> Keyboard shortcuts <kbd>?</kbd>
                        </button>
                        <hr />
                        <button onClick={act(() => toggle(filming, setFilming, "[aria-label='Find a video']"))}>
                          <Film size={14} /> {filming ? "Close video search" : "Find a video"}
                        </button>
                        <button onClick={act(() => toggle(picturing, setPicturing, "[aria-label='Make a picture of this idea']"))}>
                          <ImagePlus size={14} /> {picturing ? "Close picture drawing" : "Draw a picture"}
                        </button>
                        <button onClick={act(() => toggle(showHistory, setShowHistory, ".lesson-versions"))}>
                          <History size={14} /> {showHistory ? "Hide earlier versions" : "Earlier versions"}
                        </button>
                        <hr />
                        <div className="menu-regen">
                          <label>
                            New version
                            <select aria-label="Depth of the new version" value={depth} onChange={(e) => setDepth(e.target.value)}>
                              <option value="">Your depth</option>
                              <option value="brief">Brief</option>
                              <option value="standard">Standard</option>
                              <option value="deep">Deep</option>
                            </select>
                          </label>
                          <button className="btn" onClick={act(() => load(true))}>
                            <RefreshCw size={13} /> Regenerate
                          </button>
                        </div>
                      </div>
                    );
                  }}
                </Pop>
                <div className="progress" aria-hidden>
                  <div style={{ width: `${progress * 100}%` }} />
                </div>
              </div>
              <article className="lesson" onMouseUp={select} onKeyUp={select}>
                {readFirst && (
                  <div className="eyebrow">
                    <span className="mode-tag">After reading</span>{" "}
                    <button className="link-btn inline" onClick={onFullLesson}>
                      Show the full lesson
                    </button>
                  </div>
                )}
                <h1 className="lesson-title">{title ?? lesson.concept}</h1>
                <p className="hook">{mark(lesson.hook)}</p>
                {(lesson.shape?.length ?? 0) > 0 && (
                  <p className="lesson-shape">
                    Built around{" "}
                    {lesson.shape!.map((s) => SHAPE_WORDS[s]).filter(Boolean).join(" and ")}
                    {lesson.basis?.some((b) => b.evidence) && (
                      <Tip
                        text={`Laid out from the chapter: ${lesson.basis
                          .filter((b) => b.evidence)
                          .map((b) => `"${b.evidence!.text}"${b.evidence!.page ? ` (p. ${b.evidence!.page})` : ""}`)
                          .join("; ")}`}
                      >
                        <span className="badge" tabIndex={0}>
                          why
                        </span>
                      </Tip>
                    )}
                  </p>
                )}
                {arm === "standard" && (
                  <p className="lesson-arm">
                    <Tip text="You turned on the lesson comparison in Settings > You. This concept got the lesson anyone would get, without your profile, so adaptive and standard lessons can be compared on the same kind of check. Turn it off there to get adaptive lessons again.">
                      <span className="badge" tabIndex={0}>
                        Standard lesson, for the comparison
                      </span>
                    </Tip>
                  </p>
                )}
                {(lesson.prerequisites?.length ?? 0) > 0 && (
                  <p className="builds-on">
                    Builds on{" "}
                    {lesson.prerequisites!.map((t) => {
                      const k = plan?.concepts.findIndex((c) => c.title === t) ?? -1;
                      const done = learnt?.done.includes(`${chapter}/${k}`);
                      return k < 0 ? null : (
                        <button key={t} className={`badge link ${done ? "good" : ""}`} onClick={() => onNext(k)} title={done ? "You've read it" : "Not read yet: learn it first"}>
                          {done ? <Check size={11} strokeWidth={3} /> : <CircleDashed size={11} />} {t}
                        </button>
                      );
                    })}
                  </p>
                )}
                {(lesson.objectives?.length ?? 0) > 0 && (
                  <div className="objectives">
                    <div className="kicker">After this lesson you can</div>
                    <ul>
                      {lesson.objectives!.map((o, i) => (
                        <li key={i}>
                          {goal(o.text)}{" "}
                          {o.evidence.slice(0, 1).map((e, j) => (
                            <button key={j} className="badge link" title={`“${e.text}”`} onClick={() => openSource(e.page, e.text)}>
                              <BookOpen size={11} /> {e.page != null ? `${Cap(pageWord(format))} ${e.page}` : "In the chapter"}
                            </button>
                          ))}
                        </li>
                      ))}
                    </ul>
                  </div>
                )}
                {listening && (
                  <NarrationPanel
                    key={String(!!readFirst)}
                    bookId={bookId}
                    chapter={chapter}
                    concept={concept}
                    readFirst={!!readFirst}
                    lesson={lesson}
                    unit={Cap(pageWord(format))}
                    onSource={openSource}
                    fail={fail}
                  >
                    <ListenButton round={round} fail={fail} />
                  </NarrationPanel>
                )}
                <LessonPicture
                  key={`picture:${bookId}:${chapter}:${concept}`}
                  bookId={bookId}
                  chapter={chapter}
                  concept={concept}
                  readFirst={!!readFirst}
                  making={picturing}
                  onDone={() => setPicturing(false)}
                  fail={fail}
                />
                <LessonVideos
                  key={`videos:${bookId}:${chapter}:${concept}`}
                  bookId={bookId}
                  chapter={chapter}
                  concept={concept}
                  title={lesson.concept}
                  finding={filming}
                  fail={fail}
                />
                {showHistory && (
                  <div className="lesson-versions">
                    <LessonHistory
                      load={() => api.lessonHistory(bookId, chapter, concept, readFirst)}
                      restore={(v) =>
                        api.restoreLesson(bookId, chapter, concept, v, readFirst).then((l) => (setLesson(l), setShowHistory(false), (setExporting(null), setTranslating(null))), fail)
                      }
                    />
                  </div>
                )}

                {lesson.blocks.map((block, i) => (
                  <section
                    className={`block ${rewriting === i ? "rewriting" : ""}`}
                    key={`${round}-${i}`}
                    data-block={i}
                    aria-busy={rewriting === i}
                  >
                    {"stale" in block && block.stale && (
                      <p className="stale-note" role="note">
                        <TriangleAlert size={13} aria-hidden /> You corrected a claim this practice tests. It may be out of date.
                      </p>
                    )}
                    <SpokenItem.Provider value={spoken.part === i ? spoken.item : null}>
                      <BlockView block={block} onSource={openSource} />
                    </SpokenItem.Provider>
                    {correcting?.index === i ? (
                      <div className="correct-form">
                        <label className="kicker" htmlFor={`correct-${i}`}>Correct this claim</label>
                        <textarea
                          id={`correct-${i}`}
                          value={correcting.text}
                          rows={4}
                          maxLength={4000}
                          autoFocus
                          onChange={(e) => setCorrecting({ index: i, text: e.target.value })}
                        />
                        <div className="row">
                          <button className="btn primary" disabled={!correcting.text.trim()} onClick={saveCorrection}>
                            Save correction
                          </button>
                          <button className="btn ghost" onClick={() => setCorrecting(null)}>Cancel</button>
                          <span className="muted">The current text stays under More, Earlier versions.</span>
                        </div>
                      </div>
                    ) : (
                      <div className="block-tools">
                        {rewriting === i ? (
                          <span className="rewriting-note">Rewriting…</span>
                        ) : (
                          <Pop
                            name={`Part options for part ${i + 1}`}
                            label={
                              <>
                                <MoreHorizontal size={13} /> Options
                              </>
                            }
                          >
                            {(close) => {
                              const act = (run: () => void) => () => (close(), run());
                              return (
                                <div className="menu">
                                  {REWRITABLE.includes(block.type) && (
                                    <>
                                      <button disabled={rewriting !== null} onClick={act(() => rewrite(i, false))}>
                                        <Minimize2 size={14} /> Simpler
                                      </button>
                                      <button disabled={rewriting !== null} onClick={act(() => rewrite(i, true))}>
                                        <Maximize2 size={14} /> Deeper
                                      </button>
                                      {(block.type === "key_idea" || (block.type === "explain" && !block.question)) && (
                                        <button
                                          disabled={rewriting !== null}
                                          onClick={act(() =>
                                            setCorrecting({
                                              index: i,
                                              text: block.type === "key_idea" ? block.text : block.paragraphs.join("\n\n"),
                                            }),
                                          )}
                                        >
                                          <PenLine size={14} /> Correct claim
                                        </button>
                                      )}
                                      <hr />
                                    </>
                                  )}
                                  <button disabled={i === 0 || rewriting !== null} onClick={act(() => editPart(i, "up"))}>
                                    <ArrowUp size={14} /> Move part up
                                  </button>
                                  <button disabled={i === lesson.blocks.length - 1 || rewriting !== null} onClick={act(() => editPart(i, "down"))}>
                                    <ArrowDown size={14} /> Move part down
                                  </button>
                                  <button disabled={lesson.blocks.length < 2 || rewriting !== null} onClick={act(() => hidePart(i))}>
                                    <EyeOff size={14} /> Hide this part
                                  </button>
                                  <hr />
                                  {TRANSLATABLE.includes(block.type) && (
                                    <button
                                      disabled={rewriting !== null}
                                      aria-controls={`translate-${i}`}
                                      onClick={act(() => setTranslating(translating === i ? null : i))}
                                    >
                                      <Languages size={14} /> {translating === i ? "Close translation" : "Translate this part"}
                                    </button>
                                  )}
                                  <button
                                    disabled={rewriting !== null}
                                    aria-controls={`export-${i}`}
                                    onClick={act(() => (exporting?.index === i ? (setExporting(null), setTranslating(null)) : startExport(i)))}
                                  >
                                    <Download size={14} /> {exporting?.index === i ? "Close export" : "Export this part"}
                                  </button>
                                  <button
                                    disabled={rewriting !== null || (block.type === "explain" && !!block.question)}
                                    onClick={act(() => regenerate(i))}
                                  >
                                    <RefreshCw size={14} /> Regenerate this part
                                  </button>
                                </div>
                              );
                            }}
                          </Pop>
                        )}
                      </div>
                    )}
                    {translating === i && (
                      <TranslatePart
                        // A part changed in place starts a fresh panel, so no old translation sits beside it.
                        key={JSON.stringify(block)}
                        id={`translate-${i}`}
                        original={block}
                        load={(language) => api.partTranslation(bookId, chapter, concept, i, language, readFirst)}
                        translate={(language) => api.translatePart(bookId, chapter, concept, i, language, readFirst)}
                        render={(b) => <BlockView block={b} onSource={openSource} />}
                        onClose={() => setTranslating(null)}
                      />
                    )}
                    {exporting?.index === i && (
                      <ExportPart
                        id={`export-${i}`}
                        rights={exporting.rights}
                        page={() =>
                          partPage(
                            document.querySelector<HTMLElement>(`[data-block="${i}"]`)!,
                            block,
                            `${lesson.concept}: ${exporting.rights.kind}`,
                            `Exported from Gen Z Reading Engine. Book passages are short quotes with their pages.`,
                          )
                        }
                        save={(html) => exporter.save(i, html)}
                        onClose={() => (setExporting(null), setTranslating(null))}
                      />
                    )}
                    {deepening?.after === i && (
                      <div className="deepening" role="status">
                        <Sparkles size={13} /> Going deeper on “
                        {deepening.phrase.length > 60
                          ? `${deepening.phrase.slice(0, 60)}…`
                          : deepening.phrase}
                        ”…
                      </div>
                    )}
                  </section>
                ))}
                <HiddenParts lesson={lesson} onShow={showPart} />
                {presenting && (
                  <PresentView
                    lesson={lesson}
                    // The source panel opens in the lesson, so leave the presentation to show it.
                    render={(b) => <BlockView block={b} onSource={(page, find) => (setPresenting(false), openSource(page, find))} />}
                    onClose={() => setPresenting(false)}
                  />
                )}
                <p className="sr-only" role="status">{partNote}</p>

                <MyHighlights
                  bookId={bookId}
                  chapter={chapter}
                  concept={concept}
                  notes={notes}
                  onSource={openSource}
                  onAsk={askAbout}
                  onNotes={(all) => setNotes(lessonOnly(all))}
                  fail={fail}
                />

                <section className="block">
                  <ComicSection
                    key={`${bookId}:${chapter}:${concept}`}
                    bookId={bookId}
                    chapter={chapter}
                    concept={concept}
                    onSource={openSource}
                    fail={fail}
                  />
                </section>

                <section className="block">
                  <ExplainBack
                    bookId={bookId}
                    chapter={chapter}
                    concept={concept}
                    onSource={openSource}
                  />
                </section>

                <section className="block">
                  <CheckUnderstanding bookId={bookId} chapter={chapter} concept={concept} onSource={openSource} />
                </section>

                <Coverage bookId={bookId} chapter={chapter} lesson={lesson} onSource={openSource} />

                <section className="block finish" ref={finish}>
                  {status && status.answered < status.total ? (
                    <>
                      <h2 className="pending">Almost there</h2>
                      <p>
                        Answer the{" "}
                        {status.total - status.answered === 1
                          ? "quiz"
                          : `${status.total - status.answered} quizzes`}{" "}
                        above to complete this concept. {status.answered} of{" "}
                        {status.total} done.
                      </p>
                    </>
                  ) : status && !status.passed ? (
                    <>
                      <h2 className="pending">Worth another look</h2>
                      <p>
                        {status.firstTry} of {status.total} right on the first
                        try. Complete needs {Math.ceil(status.total * 0.8)}.
                        Reread the parts you missed, then retake the quiz.
                      </p>
                    </>
                  ) : (
                    <>
                      <h2>
                        {next !== null
                          ? "Concept complete. Keep going?"
                          : "Chapter complete"}
                      </h2>
                      <p>
                        {next !== null
                          ? `Next up: ${plan?.concepts[next].title}`
                          : "You've been through every concept in this chapter."}
                      </p>
                    </>
                  )}
                  <div className="row">
                    {status && status.answered < status.total && (
                      <button className="btn primary" onClick={toFirstOpenQuiz}>
                        Go to the quiz
                      </button>
                    )}
                    {status &&
                      status.answered === status.total &&
                      !status.passed && (
                        <button className="btn primary" onClick={retake}>
                          <RefreshCw size={13} /> Retake the quiz
                        </button>
                      )}
                    {next !== null && (
                      <button
                        className={`btn ${status?.passed ? "primary" : ""}`}
                        onClick={() => onNext(next)}
                      >
                        Next concept <ArrowRight size={14} />
                      </button>
                    )}
                    <button className="btn" onClick={onBack}>
                      Back to chapter map
                    </button>
                  </div>
                </section>
              </article>
            </div>

            <AnimatePresence>
              {selection && (
                <div
                  className="sel-anchor"
                  style={{ left: selection.x, top: selection.y }}
                >
                  <motion.div
                    className="sel-menu glass"
                    initial={{
                      opacity: 0,
                      y: 6,
                      scale: 0.96,
                      filter: "blur(4px)",
                    }}
                    animate={{
                      opacity: 1,
                      y: 0,
                      scale: 1,
                      filter: "blur(0px)",
                      transition: { duration: 0.26, ease: [0.22, 1, 0.36, 1] },
                    }}
                    exit={{
                      opacity: 0,
                      y: 4,
                      scale: 0.98,
                      filter: "blur(2px)",
                      transition: { duration: 0.16, ease: [0.4, 0, 1, 1] },
                    }}
                    onMouseDown={(e) => e.preventDefault()}
                    role="menu"
                  >
                    <button
                      role="menuitem"
                      disabled={deepening !== null}
                      onClick={goDeeper}
                    >
                      <Sparkles size={13} /> Go deeper
                    </button>
                    <button
                      role="menuitem"
                      onClick={() => annotate(selection.text)}
                    >
                      <Highlighter size={13} /> Highlight
                    </button>
                    <button role="menuitem" onClick={startNote}>
                      <StickyNote size={13} /> Add note
                    </button>
                    <button
                      role="menuitem"
                      onClick={() => (
                        dontGet(selection.text, selection.block),
                        window.getSelection()?.removeAllRanges(),
                        setSelection(null)
                      )}
                    >
                      <CircleHelp size={13} /> I don't get it
                    </button>
                    <button
                      role="menuitem"
                      onClick={() => (
                        navigator.clipboard
                          .writeText(selection.text)
                          .catch(() => {}),
                        setSelection(null)
                      )}
                    >
                      <Copy size={13} /> Copy
                    </button>
                  </motion.div>
                </div>
              )}
            </AnimatePresence>
            {open && (
              <div
                className="hl-pop glass"
                style={{ left: open.x, top: open.y }}
                role="dialog"
                aria-label="Note"
              >
                <textarea
                  autoFocus
                  value={noteText}
                  rows={3}
                  maxLength={5000}
                  aria-label="Note"
                  placeholder="Add a note…"
                  onChange={(e) => setNoteText(e.target.value)}
                  onKeyDown={(e) => e.key === "Escape" && setOpen(null)}
                />
                <div className="row">
                  {open.h ? (
                    <button className="btn ghost" onClick={removeNote}>
                      <Trash2 size={13} /> Delete
                    </button>
                  ) : (
                    <button className="btn ghost" onClick={() => setOpen(null)}>
                      Cancel
                    </button>
                  )}
                  <button className="btn primary" onClick={saveNote}>
                    Save
                  </button>
                </div>
              </div>
            )}
            {showSource && (
              <SourceDrawer
                pages={source}
                focus={focusPage}
                find={focusText}
                onClose={() => setShowSource(false)}
              />
            )}
            {showChat ? (
              <ChatPanel
                bookId={bookId}
                chapter={chapter}
                concept={concept}
                seed={chatSeed}
                onAmend={amend}
                onSource={openSource}
                onClose={() => setShowChat(false)}
              />
            ) : (
              <button
                className="chat-fab"
                style={showSource ? { right: 422 } : undefined}
                onClick={() => setShowChat(true)}
                aria-expanded={false}
              >
                <MessageCircle size={15} />
                Ask the book
              </button>
            )}
            {keys && (
              <div className="keys-pop glass" role="dialog" aria-label="Keyboard shortcuts">
                <h3>Keyboard shortcuts</h3>
                <dl>
                  {SHORTCUTS.map(([k, what]) => (
                    <div key={k}>
                      <dt>
                        <kbd>{k}</kbd>
                      </dt>
                      <dd>{what}</dd>
                    </div>
                  ))}
                </dl>
                <button className="btn" onClick={() => setKeys(false)}>
                  Close
                </button>
              </div>
            )}
          </div>
        </Marks.Provider>
      </QuizMemory.Provider>
      </Diagnose.Provider>
    </Unit.Provider>
  );
}

/** Side chat: questions about this concept, answered only from the chapter. */
function ChatPanel({
  bookId,
  chapter,
  concept,
  seed,
  onAmend,
  onSource,
  onClose,
}: {
  bookId: string;
  chapter: number;
  concept: number;
  seed: ChatSeed | null;
  /** Add an answer to the lesson; `after` null means at the end. */
  onAmend: (
    question: string,
    phrase: string | null,
    after: number | null,
  ) => Promise<void>;
  onSource: (page?: number | null, find?: string) => void;
  onClose: () => void;
}) {
  const unit = useContext(Unit);
  const [history, setHistory] = useState<QaRecord[]>([]);
  const [question, setQuestion] = useState("");
  // The answer the next question follows up on, and the passage it's about.
  const [replyTo, setReplyTo] = useState<QaRecord | null>(null);
  const [anchor, setAnchor] = useState<string | null>(null);
  const [asking, setAsking] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  // Where an "I don't get it" question came from, and answers already added.
  const [origin, setOrigin] = useState<
    Record<string, { phrase: string; after: number }>
  >({});
  const [added, setAdded] = useState<Set<string>>(new Set());
  const [adding, setAdding] = useState<string | null>(null);
  const add = (q: string) => {
    setAdding(q);
    onAmend(q, origin[q]?.phrase ?? null, origin[q]?.after ?? null)
      .then(
        () => setAdded((s) => new Set(s).add(q)),
        (e) => setProblem(errorText(e)),
      )
      .finally(() => setAdding(null));
  };
  const body = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLTextAreaElement>(null);

  useEffect(() => {
    setHistory([]);
    api.questions(bookId, chapter, concept).then(setHistory, () => {});
  }, [bookId, chapter, concept]);
  useEffect(() => input.current?.focus(), []);
  useEffect(() => {
    if (!seed) return;
    if (seed.send) {
      if (seed.phrase !== undefined)
        setOrigin((o) => ({
          ...o,
          [seed.text]: { phrase: seed.phrase!, after: seed.after ?? 0 },
        }));
      ask(seed.text, seed.phrase ?? null);
    } else {
      setQuestion(seed.text);
      input.current?.focus();
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [seed]);
  // Keep the newest message in view.
  useEffect(() => {
    body.current?.scrollTo({
      top: body.current.scrollHeight,
      behavior: "smooth",
    });
  }, [history, asking]);

  const ask = async (text?: string, about: string | null = anchor) => {
    const q = (text ?? question).trim();
    if (!q || asking) return;
    setAsking(q);
    setProblem(null);
    if (text === undefined) setQuestion("");
    try {
      const qa = await api.ask(bookId, chapter, concept, q, text === undefined ? (replyTo?.id ?? null) : null, about);
      setHistory((h) => [...h, qa]);
      setReplyTo(null);
      setAnchor(null);
    } catch (e) {
      setProblem(errorText(e));
      // Give the question back so it can be retried.
      setQuestion((current) => current || q);
    } finally {
      setAsking(null);
    }
  };

  // Threads: answers branch into follow-ups; a missing parent makes a root.
  const ids = new Set(history.map((q) => q.id));
  const roots = history.filter((q) => !q.parent || !ids.has(q.parent));
  const children = new Map<string, QaRecord[]>();
  for (const q of history)
    if (q.parent && ids.has(q.parent)) children.set(q.parent, [...(children.get(q.parent) ?? []), q]);

  return (
    <aside className="chat" aria-label="Ask the book">
      <div className="source-head">
        <h3>Ask the book</h3>
        <button
          className="btn ghost icon-btn"
          aria-label="Collapse chat"
          title="Collapse"
          onClick={onClose}
        >
          <PanelRightClose size={16} />
        </button>
      </div>
      <div className="chat-body" ref={body}>
        {history.length === 0 && !asking && (
          <p className="chat-empty">
            Something unclear? Ask about it. Answers come only from this
            chapter, with the passages they rely on.
          </p>
        )}
        {roots.map((root) => (function thread(qa: QaRecord, depth: number): ReactNode {
          return (
          <div key={qa.id} className={depth ? "qa-branch" : undefined}>
<div className="qa">
            {qa.anchor && <blockquote className="qa-anchor">{qa.anchor}</blockquote>}
            <p className="qa-q">{qa.question}</p>
            <div className={`qa-a ${qa.answer.answered ? "" : "abstain"}`}>
              {qa.answer.paragraphs.map((p, j) => (
                <p key={j}>{p}</p>
              ))}
              {qa.answer.quotes.map((q, j) => (
                <figure className="qa-quote" key={j}>
                  <blockquote>{q.text}</blockquote>
                  <footer>
                    {q.verified ? (
                      <span className="badge good">
                        <Check size={12} strokeWidth={3} /> Found in the book
                      </span>
                    ) : (
                      <Tip text="The exact wording wasn't found in the chapter text. Treat it as a paraphrase.">
                        <span className="badge warn" tabIndex={0}>
                          <TriangleAlert size={12} /> Not found word-for-word
                        </span>
                      </Tip>
                    )}
                    {q.page != null && (
                      <button
                        className="badge link"
                        onClick={() => onSource(q.page)}
                      >
                        {Cap(unit)} {q.page} <ArrowRight size={12} />
                      </button>
                    )}
                  </footer>
                </figure>
              ))}
            </div>
            {qa.answer.answered && (
              <div className="qa-add">
                {added.has(qa.question) ? (
                  <span className="muted">
                    <Check size={12} strokeWidth={3} /> Added to the lesson
                  </span>
                ) : (
                  <button
                    className="btn"
                    disabled={adding !== null}
                    onClick={() => add(qa.question)}
                  >
                    <Plus size={13} />{" "}
                    {adding === qa.question ? "Adding…" : "Add to lesson"}
                  </button>
                )}
              </div>
            )}
                      <div className="qa-follow">
              <button className="link-btn" onClick={() => (setReplyTo(qa), input.current?.focus())}>
                <CornerDownRight size={12} /> Follow up
              </button>
            </div>
          </div>
          {(children.get(qa.id) ?? []).map((c) => thread(c, depth + 1))}
          </div>
          );
        })(root, 0))}
        {asking && (
          <div className="qa">
            <p className="qa-q">{asking}</p>
            <div className="qa-a typing" role="status">
              Reading the chapter…
            </div>
          </div>
        )}
        {problem && <p className="problem">{problem}</p>}
      </div>
      {(replyTo || anchor) && (
        <div className="reply-to">
          <CornerDownRight size={12} aria-hidden />
          <span>{replyTo ? `Following up on: ${replyTo.question}` : `About: “${anchor}”`}</span>
          <button className="btn ghost icon-btn" aria-label="Ask a new question instead" onClick={() => (setReplyTo(null), setAnchor(null))}>
            ×
          </button>
        </div>
      )}
      <div className="chat-input">
        <textarea
          ref={input}
          value={question}
          rows={2}
          maxLength={1000}
          aria-label="Your question"
          placeholder="Ask about this concept…"
          onChange={(e) => setQuestion(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.shiftKey) {
              e.preventDefault();
              ask();
            }
          }}
        />
        <MicButton onText={(t) => setQuestion((q) => (q ? `${q} ${t}` : t))} onError={(e) => setProblem(errorText(e))} />
        <button
          className="btn primary"
          disabled={!!asking || !question.trim()}
          onClick={() => ask()}
        >
          Ask
        </button>
      </div>
    </aside>
  );
}

function SourceDrawer({
  pages,
  focus,
  find,
  onClose,
}: {
  pages: SourcePage[] | null;
  focus: number | null;
  /** The cited words, marked on the focused page. */
  find: string | null;
  onClose: () => void;
}) {
  const body = useRef<HTMLDivElement>(null);
  const unit = useContext(Unit);
  useEffect(() => {
    if (focus === null || !pages) return;
    const el = body.current?.querySelector<HTMLElement>(
      `[data-page="${focus}"]`,
    );
    if (el) {
      (el.querySelector("mark.cited") ?? el).scrollIntoView({ behavior: "smooth", block: find ? "center" : "start" });
      el.classList.remove("flash");
      void el.offsetWidth;
      el.classList.add("flash");
    }
  }, [focus, find, pages]);
  return (
    <aside className="source" aria-label="Original text">
      <div className="source-head">
        <h3>Original text</h3>
        <button
          className="btn ghost icon-btn"
          aria-label="Close original text"
          onClick={onClose}
        >
          ×
        </button>
      </div>
      <div className="source-body" ref={body}>
        {!pages ? (
          <p className="hint">Loading…</p>
        ) : pages.every((p) => !p.text.trim()) ? (
          <p className="hint">The book's text isn't here. Add the same book file to your library to see it.</p>
        ) : (
          pages.map((p) => (
            <div className="source-page" key={p.page} data-page={p.page}>
              <div className="pno">
                {Cap(unit)} {p.page}
              </div>
              <p>
                {find && p.page === focus
                  ? marked(p.text, [], () => {}, [{ key: "cited", text: find, wrap: (t) => <mark className="cited">{t}</mark> }])
                  : p.text}
              </p>
            </div>
          ))
        )}
      </div>
    </aside>
  );
}

// ---------------------------------------------------------------- blocks

/** Where a claim comes from: verified passages to open, or an honest label. */
function Sources({
  evidence,
  corrected,
  onSource,
}: {
  evidence?: Evidence[];
  corrected?: boolean;
  onSource: (page?: number | null, find?: string) => void;
}) {
  const unit = useContext(Unit);
  return (
    <div className="sources">
      {corrected && (
        <Tip text="You corrected this. The earlier version is kept in the lesson's history.">
          <span className="badge accent" tabIndex={0}>
            <Check size={11} strokeWidth={3} /> Corrected by you
          </span>
        </Tip>
      )}
      {evidence?.length ? (
        evidence.map((e, i) => (
          <button
            key={i}
            className="badge link"
            title={`“${e.text}”`}
            onClick={() => onSource(e.page, e.text)}
          >
            <BookOpen size={11} /> {e.page != null ? `${Cap(unit)} ${e.page}` : "In the chapter"}
          </button>
        ))
      ) : (
        <Tip text="No passage in the chapter was cited for this. It is the AI's reading of the book, so check it against the text.">
          <span className="badge ai" tabIndex={0}>
            <Sparkles size={11} /> Interpretation
          </span>
        </Tip>
      )}
    </div>
  );
}

/** Every saved version of the lesson; restoring one keeps the rest. */
function LessonHistory({
  load,
  restore,
}: {
  load: () => Promise<{ change: string; at: string; blocks: number }[]>;
  restore: (version: number) => void;
}) {
  const [versions, setVersions] = useState<{ change: string; at: string; blocks: number }[] | null>(null);
  // Loaded once per mount; the parent remounts it (key) after a change.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  useEffect(() => void load().then(setVersions, () => setVersions([])), []);
  if (!versions) return <p className="hint">Loading history…</p>;
  return (
    <div className="card lesson-history" style={{ margin: "-24px 0 40px" }}>
      <div className="kicker">Versions of this lesson, newest first</div>
      <ol>
        {versions
          .map((v, i) => ({ ...v, i }))
          .reverse()
          .map((v, n) => (
            <li key={v.i}>
              <span>{changeLabel(v.change)}</span>
              <span className="muted">
                {v.at ? new Date(v.at).toLocaleString() : "Earlier"} · {v.blocks} parts
              </span>
              {n === 0 ? (
                <span className="badge good">Current</span>
              ) : (
                <button className="btn ghost" onClick={() => restore(v.i)}>
                  Restore
                </button>
              )}
            </li>
          ))}
      </ol>
    </div>
  );
}

/** Which pages of the chapter its lessons cite, and which they skip. */
function Coverage({
  bookId,
  chapter,
  lesson,
  onSource,
}: {
  bookId: string;
  chapter: number;
  /** Reloads when the lesson changes. */
  lesson: Lesson;
  onSource: (page?: number | null) => void;
}) {
  const unit = useContext(Unit);
  const [c, setC] = useState<{ pages: number[]; cited: number[] } | null>(null);
  useEffect(() => void api.chapterCoverage(bookId, chapter).then(setC, () => {}), [bookId, chapter, lesson]);
  if (!c || !c.pages.length) return null;
  const skipped = c.pages.filter((p) => !c.cited.includes(p));
  return (
    <section className="block coverage">
      <div className="kicker">Coverage</div>
      <p>
        This chapter's lessons cite {c.cited.length} of its {c.pages.length} {unit}s.
        {skipped.length ? ` Not cited yet:` : " Every one is cited."}
      </p>
      {skipped.length > 0 && (
        <div className="chips">
          {skipped.slice(0, 24).map((p) => (
            <button key={p} className="badge link" onClick={() => onSource(p)}>
              {Cap(unit)} {p}
            </button>
          ))}
          {skipped.length > 24 && <span className="muted">and {skipped.length - 24} more</span>}
        </div>
      )}
    </section>
  );
}

/** Shown in place of a part of a lesson that can't be drawn. */
function Unreadable() {
  return (
    <div className="card unreadable" role="note">
      <TriangleAlert size={15} aria-hidden /> This part of the lesson couldn't be shown. The rest is unaffected.
    </div>
  );
}

function BlockView({
  block,
  onSource,
}: {
  block: Block;
  onSource: (page?: number | null, find?: string) => void;
}) {
  const unit = useContext(Unit);
  const m = useContext(Marks);
  switch (block.type) {
    case "explain":
      return (
        <div className={`explain ${block.asked ? "added" : ""}`}>
          {block.question ? (
            <div className="amend-head">
              <div className="kicker">
                Your amendment{" "}
                <span className="badge ai">
                  <Sparkles size={11} /> From the chat
                </span>
              </div>
              {block.asked && (
                <blockquote className="amend-orig">{block.asked}</blockquote>
              )}
              <p className="amend-q">{block.question}</p>
            </div>
          ) : (
            block.asked && (
              <div className="kicker">
                You asked to go deeper on “
                {block.asked.length > 80
                  ? `${block.asked.slice(0, 80)}…`
                  : block.asked}
                ”{" "}
                <span className="badge ai">
                  <Sparkles size={11} /> Added for you
                </span>
              </div>
            )
          )}
          <h2 className="block-title">{block.title}</h2>
          {block.paragraphs.map((p, i) => (
            <p key={i}>{m(p)}</p>
          ))}
          {!block.question && <Sources evidence={block.evidence} corrected={block.corrected} onSource={onSource} />}
        </div>
      );
    case "key_idea":
      return (
        <div className="key-idea">
          <div className="kicker">Key idea</div>
          <p>{m(block.text)}</p>
          <Sources evidence={block.evidence} corrected={block.corrected} onSource={onSource} />
        </div>
      );
    case "analogy":
      return (
        <div className="card analogy">
          <div className="bulb" aria-hidden>
            <Lightbulb size={22} />
          </div>
          <div>
            <div className="kicker">
              Think of it like this{" "}
              <Tip text="An everyday comparison written by the AI. It is not in the book.">
                <span className="badge ai" tabIndex={0}>
                  <Sparkles size={11} /> Illustration
                </span>
              </Tip>
            </div>
            <p>{m(block.text)}</p>
          </div>
        </div>
      );
    case "diagram":
      return (
        <Diagram
          title={block.title}
          nodes={block.nodes}
          edges={block.edges}
          footer={<Sources evidence={block.evidence} onSource={onSource} />}
        />
      );
    case "plot":
      return <Plot {...block} footer={<Sources evidence={block.evidence} onSource={onSource} />} />;
    case "equation":
      return <Equation {...block} footer={<Sources evidence={block.evidence} onSource={onSource} />} />;
    case "balance":
      return <Balance title={block.title} left={block.left} right={block.right} factors={block.factors} />;
    case "dial":
      return <Dial title={block.title} input={block.input} low={block.low} high={block.high} stages={block.stages} />;
    case "scene":
      return <Scene {...block} />;
    case "steps":
      return <Steps title={block.title} steps={block.steps} />;
    case "compare":
      return (
        <div className="card compare">
          <h2 className="block-title">{block.title}</h2>
          <div style={{ overflowX: "auto" }}>
            <table>
              <thead>
                <tr>
                  <th />
                  {block.columns.map((c, i) => (
                    <th key={i}>{c}</th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {block.rows.map((r, i) => (
                  <tr key={i}>
                    <td>{r.label}</td>
                    {r.cells.map((c, j) => (
                      <td key={j}>{c}</td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      );
    case "timeline":
      return <Timeline title={block.title} events={block.events} onSource={onSource} />;
    case "quote":
      return (
        <figure className="card quote" style={{ margin: 0 }}>
          <span className="mark" aria-hidden>
            “
          </span>
          <blockquote>{m(block.text)}</blockquote>
          <footer>
            {block.verified ? (
              <span className="badge good">
                <Check size={12} strokeWidth={3} /> Found in the book
              </span>
            ) : (
              <Tip text="The exact wording wasn't found in the chapter text. Treat it as a paraphrase.">
                <span className="badge warn" tabIndex={0}>
                  <TriangleAlert size={12} /> Not found word-for-word
                </span>
              </Tip>
            )}
            {block.page != null && (
              <button
                className="badge link"
                onClick={() => onSource(block.page)}
              >
                {Cap(unit)} {block.page} <ArrowRight size={12} />
              </button>
            )}
          </footer>
        </figure>
      );
    case "quiz":
      return <Quiz {...block} />;
    case "flashcards":
      return <Flashcards cards={block.cards} />;
    case "scenario":
      return <Scenario situation={block.situation} choices={block.choices} steps={block.steps} onSource={onSource} />;
    default:
      return <Unreadable />;
    case "counterpoint":
      return (
        <div className="card counterpoint">
          <div className="side author">
            <div className="kicker">The author argues</div>
            <p>{m(block.claim)}</p>
            {block.page != null && (
              <button
                className="badge link"
                onClick={() => onSource(block.page)}
              >
                {Cap(unit)} {block.page} <ArrowRight size={12} />
              </button>
            )}
          </div>
          <div className="side critic">
            <div className="kicker">
              The strongest objection{" "}
              <Tip text="Written by the AI to test the argument. It is not in the book.">
                <span className="badge ai" tabIndex={0}>
                  <Sparkles size={11} /> AI, not the book
                </span>
              </Tip>
            </div>
            <p>{m(block.counter)}</p>
          </div>
        </div>
      );
  }
}

/** Layered left-to-right layout: column = longest path from a root. */
function layout(nodes: DiagramNode[], edges: DiagramEdge[]) {
  const level = new Map(nodes.map((n) => [n.id, 0]));
  for (let pass = 0; pass < nodes.length; pass++) {
    for (const e of edges) {
      const next = (level.get(e.from) ?? 0) + 1;
      if (next > (level.get(e.to) ?? 0) && next < nodes.length)
        level.set(e.to, next);
    }
  }
  const columns: DiagramNode[][] = [];
  for (const n of nodes) (columns[level.get(n.id) ?? 0] ??= []).push(n);
  const packed = columns.filter(Boolean);
  const W = 172,
    H = 58,
    GX = 74,
    GY = 26;
  const tallest = Math.max(...packed.map((c) => c.length));
  const pos = new Map<string, { x: number; y: number }>();
  packed.forEach((col, ci) =>
    col.forEach((n, ri) =>
      pos.set(n.id, {
        x: ci * (W + GX),
        y: ri * (H + GY) + ((tallest - col.length) * (H + GY)) / 2,
      }),
    ),
  );
  return {
    pos,
    W,
    H,
    width: packed.length * (W + GX) - GX,
    height: tallest * (H + GY) - GY,
  };
}

function wrap(label: string, max = 20): string[] {
  const words = label.split(/\s+/);
  const lines: string[] = [""];
  for (const w of words) {
    const cur = lines[lines.length - 1];
    if ((cur + " " + w).trim().length > max && cur) lines.push(w);
    else lines[lines.length - 1] = (cur + " " + w).trim();
  }
  if (lines.length > 2)
    return [
      lines[0],
      lines
        .slice(1)
        .join(" ")
        .slice(0, max - 1) + "…",
    ];
  return lines;
}

/** Boxes and arrows. Start, end and decision nodes make it a flowchart.
    Arrow keys walk the arrows; a filter keeps only what touches the
    selected box; zoom enlarges the drawing inside its frame. */
function Diagram({
  title,
  nodes,
  edges,
  footer,
}: {
  title: string;
  nodes: DiagramNode[];
  edges: DiagramEdge[];
  footer?: ReactNode;
}) {
  const [active, setActive] = useState<string | null>(null);
  const [only, setOnly] = useState(false);
  const [zoom, setZoom] = useState(1);
  const refs = useRef(new Map<string, SVGGElement>());
  const { pos, W, H, width, height } = useMemo(
    () => layout(nodes, edges),
    [nodes, edges],
  );
  const pad = 30;
  const activeNode = nodes.find((n) => n.id === active);
  const label = (id: string) => nodes.find((n) => n.id === id)?.label ?? id;
  const near = new Set(
    active
      ? [active, ...edges.flatMap((e) => (e.from === active ? [e.to] : e.to === active ? [e.from] : []))]
      : nodes.map((n) => n.id),
  );
  // V02: play the chart box by box in the order the arrows lead.
  const order = useMemo(() => walkOrder(nodes, edges), [nodes, edges]);
  const at = active ? order.indexOf(active) : -1;
  const player = usePlayer(order.length, at, (i) => setActive(order[i]), (item) => order.indexOf(nodes[item]?.id));
  const reached = new Set(order.slice(0, at + 1));
  const shown = (id: string) => (!only || near.has(id)) && (!player.playing || reached.has(id));
  const flow = nodes.some((n) => n.kind && n.kind !== "step");
  const go = (id?: string) => id && refs.current.get(id)?.focus();
  const onKey = (n: DiagramNode, k: React.KeyboardEvent) => {
    const outs = edges.filter((e) => e.from === n.id).map((e) => e.to);
    const ins = edges.filter((e) => e.to === n.id).map((e) => e.from);
    if (k.key === "ArrowRight" || k.key === "ArrowDown") go(outs[0]);
    else if (k.key === "ArrowLeft" || k.key === "ArrowUp") go(ins[0]);
    else return;
    k.preventDefault();
  };
  const describe = [
    `${flow ? "Flowchart" : "Diagram"} with ${nodes.length} boxes.`,
    ...nodes.map((n) => {
      const outs = edges.filter((e) => e.from === n.id);
      const kind = n.kind === "decision" ? "Decision" : n.kind === "start" ? "Start" : n.kind === "end" ? "End" : "";
      const head = `${kind ? `${kind}: ` : ""}${n.label}${n.detail ? ` (${n.detail.replace(/\.$/, "")})` : ""}`;
      if (!outs.length) return `${head}.`;
      return `${head} ${outs.map((e) => `${e.label ? `${e.label}, ` : ""}leads to ${label(e.to)}`).join("; ")}.`;
    }),
  ].join(" ");
  return (
    <div className="card diagram">
      <div className="diagram-head">
        <h2 className="block-title">{title}</h2>
        <div className="diagram-tools" role="toolbar" aria-label="Diagram view">
          {order.length > 1 && <PlayControls player={player} label={title} />}
          <button
            className={`chip ${only ? "on" : ""}`}
            aria-pressed={only}
            disabled={!active}
            onClick={() => setOnly(!only)}
            title="Show only the boxes linked to the selected one"
          >
            <Filter size={12} /> Linked only
          </button>
          <button className="chip" aria-label="Zoom out" disabled={zoom <= 1} onClick={() => setZoom(Math.max(1, zoom - 0.5))}>
            <ZoomOut size={13} />
          </button>
          <button className="chip" aria-label="Zoom in" disabled={zoom >= 3} onClick={() => setZoom(Math.min(3, zoom + 0.5))}>
            <ZoomIn size={13} />
          </button>
        </div>
      </div>
      <div className="diagram-view">
        <svg
          viewBox={`${-pad} ${-pad} ${width + pad * 2} ${height + pad * 2}`}
          style={{ width: `${zoom * 100}%` }}
          role="group"
          aria-label={`${title}. Use the arrow keys to follow the arrows.`}
        >
          <defs>
            <marker
              id="arrow"
              viewBox="0 0 10 10"
              refX="9"
              refY="5"
              markerWidth="7"
              markerHeight="7"
              orient="auto-start-reverse"
            >
              <path
                d="M0 0L10 5L0 10z"
                fill="currentColor"
                style={{ color: "var(--accent)" }}
              />
            </marker>
          </defs>
          {edges.map((e, i) => {
            const a = pos.get(e.from)!,
              b = pos.get(e.to)!;
            const forward = b.x > a.x;
            const [x1, y1] = forward
              ? [a.x + W, a.y + H / 2]
              : [a.x + W / 2, a.y + H];
            const [x2, y2] = forward
              ? [b.x, b.y + H / 2]
              : [b.x + W / 2, b.y + H];
            const d = forward
              ? `M${x1} ${y1} C${x1 + 40} ${y1} ${x2 - 40} ${y2} ${x2} ${y2}`
              : `M${x1} ${y1} C${x1} ${y1 + 50} ${x2} ${y2 + 50} ${x2} ${y2}`;
            const dim = !(shown(e.from) && shown(e.to)) || (only && e.from !== active && e.to !== active);
            return (
              <g key={i} className={dim ? "dim" : ""}>
                <path
                  className="edge"
                  d={d}
                  markerEnd="url(#arrow)"
                  style={{ animationDelay: `${i * 120}ms` }}
                />
                {e.label && (
                  <text
                    className="edge-label"
                    x={(x1 + x2) / 2}
                    y={(y1 + y2) / 2 - 6 + (forward ? 0 : 36)}
                    textAnchor="middle"
                  >
                    {e.label}
                  </text>
                )}
              </g>
            );
          })}
          {nodes.map((n) => {
            const p = pos.get(n.id)!;
            const lines = wrap(n.label, n.kind === "decision" ? 16 : 20);
            const kind = n.kind ?? "step";
            return (
              <g
                key={n.id}
                ref={(el) => {
                  if (el) refs.current.set(n.id, el);
                  else refs.current.delete(n.id);
                }}
                className={`node ${kind} ${active === n.id ? "active" : ""} ${shown(n.id) ? "" : "dim"}`}
                transform={`translate(${p.x} ${p.y})`}
                tabIndex={0}
                role="button"
                aria-label={`${kind === "step" ? "" : `${kind}: `}${n.label}`}
                onClick={() => (player.stop(), setActive(n.id))}
                onFocus={() => (player.stop(), setActive(n.id))}
                onMouseEnter={() => !only && !player.playing && setActive(n.id)}
                onKeyDown={(k) => onKey(n, k)}
              >
                {kind === "decision" ? (
                  <polygon points={`${W / 2},-8 ${W},${H / 2} ${W / 2},${H + 8} 0,${H / 2}`} />
                ) : (
                  <rect width={W} height={H} rx={kind === "step" ? 14 : H / 2} />
                )}
                {lines.map((l, i) => (
                  <text
                    key={i}
                    x={W / 2}
                    y={H / 2 + (i - (lines.length - 1) / 2) * 17 + 5}
                    textAnchor="middle"
                  >
                    {l}
                  </text>
                ))}
              </g>
            );
          })}
        </svg>
      </div>
      <div className="node-detail" aria-live="polite">
        {activeNode ? (
          <>
            <strong>{activeNode.label}.</strong> {activeNode.detail}
            {edges.some((e) => e.from === activeNode.id && e.label) && (
              <span className="node-ways">
                {edges
                  .filter((e) => e.from === activeNode.id)
                  .map((e) => `${e.label || "next"}: ${label(e.to)}`)
                  .join(" · ")}
              </span>
            )}
          </>
        ) : (
          <span className="hint">Hover, tap or tab to a box to see what it means.</span>
        )}
      </div>
      <Describe text={describe} />
      {footer}
    </div>
  );
}

/** Leading number in a date, for placing events in proportion; BC counts down. */
function yearOf(when: string): number | null {
  const m = when.match(/(\d[\d,]*)/);
  if (!m) return null;
  const n = Number(m[1].replace(/,/g, ""));
  return /\bB\.?C/i.test(when) ? -n : n;
}

/** Events on a line, in proportion when every date has a number. The arrow
    keys step through them; a period filter narrows the line. */
function Timeline({
  title,
  events,
  onSource,
}: {
  title: string;
  events: TimelineEvent[];
  onSource: (page?: number | null, find?: string) => void;
}) {
  const m = useContext(Marks);
  const unit = useContext(Unit);
  const periods = [...new Set(events.map((e) => e.period).filter((p): p is string => !!p))];
  const [period, setPeriod] = useState<string | null>(null);
  const list = events.filter((e) => !period || e.period === period);
  const [i, setI] = useState(0);
  const at = Math.min(i, list.length - 1);
  const e = list[at];
  const player = usePlayer(list.length, at, setI, (item) => list.indexOf(events[item]));
  const pick = (k: number) => (player.stop(), setI(k));
  const years = list.map((x) => yearOf(x.when));
  const numeric = years.every((y) => y != null) && new Set(years).size > 1;
  const [y0, y1] = numeric ? [Math.min(...(years as number[])), Math.max(...(years as number[]))] : [0, 1];
  const left = (k: number) =>
    list.length === 1 ? 50 : numeric ? ((years[k]! - y0) / (y1 - y0)) * 100 : (k / (list.length - 1)) * 100;
  // Dots close together would print their labels on top of each other: the current one wins, then left to right.
  // shortcut: a fixed 15% gap assumes the lesson column width, measure the labels if the track gets narrower.
  const labelled = new Set([at]);
  list.forEach((_, k) => {
    if ([...labelled].every((j) => Math.abs(left(j) - left(k)) >= 15)) labelled.add(k);
  });
  const key = (k: React.KeyboardEvent) => {
    const next = { ArrowRight: at + 1, ArrowDown: at + 1, ArrowLeft: at - 1, ArrowUp: at - 1, Home: 0, End: list.length - 1 }[k.key];
    if (next == null) return;
    k.preventDefault();
    pick(Math.max(0, Math.min(list.length - 1, next)));
  };
  const source = e?.evidence?.[0];
  return (
    <div className="card timeline-card">
      <div className="kicker">Timeline</div>
      <h2 className="block-title">{title}</h2>
      {periods.length > 1 && (
        <div className="chips" role="group" aria-label="Period">
          {[null, ...periods].map((p) => (
            <button
              key={p ?? "all"}
              className={`chip ${period === p ? "on" : ""}`}
              aria-pressed={period === p}
              onClick={() => {
                setPeriod(p);
                pick(0);
              }}
            >
              {p ?? "All"}
            </button>
          ))}
        </div>
      )}
      <div
        className="tl-track"
        role="listbox"
        tabIndex={0}
        aria-label={`${title}. Use the arrow keys to step through the events.`}
        aria-activedescendant={`tl-${title.length}-${at}`}
        onKeyDown={key}
      >
        <div className="tl-line" />
        {list.map((x, k) => (
          <button
            key={k}
            id={`tl-${title.length}-${k}`}
            role="option"
            aria-selected={k === at}
            tabIndex={-1}
            className={`tl-dot ${k === at ? "on" : ""} ${k < at ? "past" : ""}`}
            style={{ left: `${left(k)}%` }}
            onClick={() => pick(k)}
            title={`${x.when}: ${x.what}`}
          >
            {/* A long "when" would collide with its neighbours under the dots; the body shows it whole. */}
            {labelled.has(k) && <span className="tl-when">{x.when.length <= 14 ? x.when : k + 1}</span>}
          </button>
        ))}
      </div>
      <div aria-live="polite">
      {e && (
        <motion.div
          className="tl-body"
          key={`${period}-${at}`}
          initial={{ opacity: 0, y: 8 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{ type: "spring", stiffness: 260, damping: 26 }}
        >
          <div className="when">
            {e.when}
            {e.period && !period && <span className="muted"> · {e.period}</span>}
          </div>
          <p>{m(e.what)}</p>
          {source && (
            <button className="badge link" title={`“${source.text}”`} onClick={() => onSource(source.page, source.text)}>
              <BookOpen size={11} /> {source.page != null ? `${Cap(unit)} ${source.page}` : "In the chapter"}
            </button>
          )}
        </motion.div>
      )}
      </div>
      <div className="step-nav">
        <button className="btn ghost" disabled={at <= 0} onClick={() => pick(at - 1)}>
          <ChevronLeft size={14} /> Earlier
        </button>
        <PlayControls player={player} label={title} />
        <span>
          {at + 1} / {list.length}
        </span>
        <button className="btn" disabled={at >= list.length - 1} onClick={() => pick(at + 1)}>
          Later <ChevronRight size={14} />
        </button>
      </div>
      <Describe text={list.map((x) => `${x.when}: ${x.what}${x.evidence?.[0]?.page != null ? ` (${unit} ${x.evidence[0].page})` : ""}`).join(". ")} />
    </div>
  );
}

function Steps({
  title,
  steps,
}: {
  title: string;
  steps: { title: string; detail: string }[];
}) {
  const [i, setI] = useState(0);
  const m = useContext(Marks);
  const step = steps[i];
  const player = usePlayer(steps.length, i, setI);
  const pick = (j: number) => (player.stop(), setI(j));
  return (
    <div className="card">
      <div className="kicker">Step by step</div>
      <h2 className="block-title">{title}</h2>
      <div className="steps-track">
        {steps.map((s, j) => (
          <button
            key={j}
            aria-label={`Step ${j + 1}: ${s.title}`}
            className={j <= i ? "done" : ""}
            onClick={() => pick(j)}
          />
        ))}
      </div>
      <div aria-live="polite">
      <motion.div
        className="step-body"
        key={i}
        initial={{ opacity: 0, y: 10 }}
        animate={{ opacity: 1, y: 0 }}
        transition={{ type: "spring", stiffness: 260, damping: 26 }}
      >
        <h3>
          {i + 1}. {step.title}
        </h3>
        <p>{m(step.detail)}</p>
      </motion.div>
      </div>
      <div className="step-nav">
        <button
          className="btn ghost"
          disabled={i === 0}
          onClick={() => pick(i - 1)}
        >
          <ChevronLeft size={14} /> Back
        </button>
        <PlayControls player={player} label={title} />
        <span>
          {i + 1} / {steps.length}
        </span>
        <button
          className="btn"
          disabled={i === steps.length - 1}
          onClick={() => pick(i + 1)}
        >
          Next <ChevronRight size={14} />
        </button>
      </div>
    </div>
  );
}

export function Quiz({
  question,
  options,
  answer,
  explanation,
}: {
  question: string;
  options: string[];
  answer: number;
  explanation: string;
}) {
  // Earlier picks for this question come back when the lesson is reopened.
  const memory = useContext(QuizMemory);
  const saved = memory.picks(question);
  const [picked, setPicked] = useState<number | null>(
    saved.length ? saved[saved.length - 1] : null,
  );
  const [tries, setTries] = useState<number[]>(
    saved.filter((o) => o !== answer),
  );
  const solved = picked === answer;
  const diagnose = useContext(Diagnose);
  const [why, setWhy] = useState<string | null>(null);
  const [asking, setAsking] = useState(false);
  const explainWrong = () => {
    if (picked === null || !diagnose) return;
    setAsking(true);
    diagnose(question, picked).then(setWhy, (e) => setWhy(errorText(e))).finally(() => setAsking(false));
  };
  return (
    <div className={`card quiz ${solved ? "solved" : ""}`}>
      <div className="kicker">Check yourself</div>
      <h3>{question}</h3>
      <div className="options">
        {options.map((o, i) => {
          const state =
            i === answer && solved ? "right" : tries.includes(i) ? "wrong" : "";
          return (
            <button
              key={i}
              className={`option ${state}`}
              disabled={solved || tries.includes(i)}
              onClick={() => {
                setPicked(i);
                if (i !== answer) setTries([...tries, i]);
                memory.pick(question, i, answer);
              }}
            >
              <span className="letter">{String.fromCharCode(65 + i)}</span>
              {o}
            </button>
          );
        })}
      </div>
      {picked !== null && (
        <div className={`feedback ${solved ? "right" : "wrong"}`} role="status">
          <strong>
            {solved
              ? tries.length
                ? "Got it."
                : "Exactly right!"
              : "Not quite. Try another."}
          </strong>
          {solved && explanation}
          {!solved && diagnose && !why && (
            <button className="link-btn" disabled={asking} onClick={explainWrong}>
              {asking ? "Finding what went wrong…" : "Why was that wrong?"}
            </button>
          )}
        </div>
      )}
      {why && (
        <p className="diagnosis" role="status">
          <strong>Likely mix-up:</strong> {why} A part below explains it another way.
        </p>
      )}
    </div>
  );
}

function Flashcards({ cards }: { cards: { front: string; back: string }[] }) {
  const [i, setI] = useState(0);
  const [flipped, setFlipped] = useState(false);
  const go = (n: number) => {
    setFlipped(false);
    setI((n + cards.length) % cards.length);
  };
  return (
    <div className="card">
      <div className="kicker">Flashcards</div>
      <div className="deck">
        <button
          className={`flashcard ${flipped ? "flipped" : ""}`}
          onClick={() => setFlipped(!flipped)}
          aria-label={flipped ? cards[i].back : cards[i].front}
        >
          <div className="face front">
            <small>Question</small>
            {cards[i].front}
          </div>
          <div className="face back">
            <small>Answer</small>
            {cards[i].back}
          </div>
        </button>
      </div>
      <div className="deck-nav">
        <button
          className="btn ghost"
          onClick={() => go(i - 1)}
          aria-label="Previous card"
        >
          <ChevronLeft size={16} />
        </button>
        <span>
          Card {i + 1} of {cards.length} · click to flip
        </span>
        <button
          className="btn ghost"
          onClick={() => go(i + 1)}
          aria-label="Next card"
        >
          <ChevronRight size={16} />
        </button>
      </div>
    </div>
  );
}

/** A decision played step by step. Each choice shows its consequence and
    the passage it rests on, then leads to the next decision or to an end.
    The first run to an end is kept as evidence; replays are free. */
function Scenario({
  situation,
  choices,
  steps = [],
  onSource,
}: {
  situation: string;
  choices: ScenarioChoice[];
  steps?: ScenarioStep[];
  onSource: (page?: number | null, find?: string) => void;
}) {
  const memory = useContext(QuizMemory);
  const unit = useContext(Unit);
  const m = useContext(Marks);
  const [trail, setTrail] = useState<{ at: string | null; pick: number }[]>([]);
  const [run, setRun] = useState(0);
  const stepOf = (id: string | null) =>
    id == null ? { situation, choices } : (steps.find((x) => x.id === id) ?? { situation: "", choices: [] });
  const taken = trail.map((t) => stepOf(t.at).choices[t.pick]);
  const last = taken[taken.length - 1];
  const ended = !!last && !last.next;
  const best = taken.every((c) => c.best);
  const at = trail.length === 0 ? null : (last?.next ?? null);
  const pick = (i: number) => {
    const next = [...trail, { at, pick: i }];
    setTrail(next);
    const c = stepOf(at).choices[i];
    if (!c.next && run === 0)
      memory.played?.(situation, next.map((t) => stepOf(t.at).choices[t.pick].label), [...taken, c].every((x) => x.best));
  };
  const cite = (c: ScenarioChoice) => {
    const e = c.evidence?.[0];
    return e ? (
      <button className="badge link" title={`“${e.text}”`} onClick={() => onSource(e.page, e.text)}>
        <BookOpen size={11} /> {e.page != null ? `${Cap(unit)} ${e.page}` : "In the chapter"}
      </button>
    ) : (
      <span className="badge ai">
        <Sparkles size={11} /> Interpretation
      </span>
    );
  };
  const deep = steps.length > 0;
  return (
    <div className="card scenario">
      <div className="kicker">What would you do?</div>
      {trail.map((t, k) => {
        const st = stepOf(t.at);
        const c = st.choices[t.pick];
        return (
          <div className="sc-done" key={`${run}-${k}`}>
            <p className="situation">{m(st.situation)}</p>
            <div className={`sc-pick ${c.best ? "right" : "wrong"}`}>
              <span className="sc-label">
                {deep && <span className="muted">Decision {k + 1}: </span>}
                {c.label}
              </span>
              <span className="outcome" aria-live="polite">
                {m(c.outcome)}
              </span>
              {cite(c)}
            </div>
          </div>
        );
      })}
      {!ended && (
        <div key={`${run}-${trail.length}`}>
          <p className="situation">{m(stepOf(at).situation)}</p>
          <div className="options" role="group" aria-label={deep ? `Decision ${trail.length + 1}` : "Choices"}>
            {stepOf(at).choices.map((c, i) => (
              <button key={i} className="option" style={{ animation: "none" }} onClick={() => pick(i)}>
                <span>{c.label}</span>
              </button>
            ))}
          </div>
        </div>
      )}
      {ended && (
        <div className={`sc-end ${best ? "good" : ""}`}>
          <strong>{best ? "You kept to the author's reasoning at every step." : "This path strays from the author's reasoning."}</strong>{" "}
          {deep && `${taken.length} ${taken.length === 1 ? "decision" : "decisions"}.`}
          <button
            className="btn ghost"
            onClick={() => {
              setTrail([]);
              setRun(run + 1);
            }}
          >
            <RefreshCw size={13} /> Try another path
          </button>
        </div>
      )}
    </div>
  );
}

/** The learner explains the concept in their own words; the AI checks it against the chapter. */
function ExplainBack({
  bookId,
  chapter,
  concept,
  onSource,
}: {
  bookId: string;
  chapter: number;
  concept: number;
  onSource: (page?: number | null, find?: string) => void;
}) {
  const unit = useContext(Unit);
  const [last, setLast] = useState<ExplainRecord | null>(null);
  const [text, setText] = useState("");
  const [checking, setChecking] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);

  useEffect(() => {
    api.explanations(bookId, chapter, concept).then(
      (all) => setLast(all[all.length - 1] ?? null),
      () => {},
    );
  }, [bookId, chapter, concept]);

  const check = async () => {
    setChecking(true);
    setProblem(null);
    try {
      setLast(await api.explainBack(bookId, chapter, concept, text));
      setText("");
    } catch (e) {
      setProblem(errorText(e));
    } finally {
      setChecking(false);
    }
  };

  const verdict = {
    solid: "You've got it",
    partial: "Mostly there",
    off: "Not quite yet",
  };
  const f = last?.feedback;
  return (
    <div className="card explain-back">
      <div className="kicker">Explain it back</div>
      <h3 className="block-title">Say it in your own words</h3>
      <p className="muted">
        Two or three sentences, as if telling a friend. The AI compares it with
        the chapter and shows what you missed.
      </p>
      {f && (
        <div className={`eb-result ${f.verdict}`} role="status">
          <div className="eb-verdict">{verdict[f.verdict]}</div>
          <blockquote className="eb-yours">{last.explanation}</blockquote>
          {f.got.length > 0 && (
            <div className="eb-list good">
              <h4>
                <Check size={13} strokeWidth={3} /> You got
              </h4>
              <ul>
                {f.got.map((x, i) => (
                  <li key={i}>{x}</li>
                ))}
              </ul>
            </div>
          )}
          {f.missed.length > 0 && (
            <div className="eb-list missed">
              <h4>
                <CircleDashed size={13} /> You left out
              </h4>
              <ul>
                {f.missed.map((x, i) => (
                  <li key={i}>{x}</li>
                ))}
              </ul>
            </div>
          )}
          {f.wrong.length > 0 && (
            <div className="eb-list wrong">
              <h4>
                <TriangleAlert size={13} /> Doesn't match the chapter
              </h4>
              <ul>
                {f.wrong.map((x, i) => (
                  <li key={i}>{x}</li>
                ))}
              </ul>
            </div>
          )}
          {f.quotes.map((q, i) => (
            <figure className="qa-quote" key={i}>
              <blockquote>{q.text}</blockquote>
              <footer>
                {q.verified ? (
                  <span className="badge good">
                    <Check size={12} strokeWidth={3} /> Found in the book
                  </span>
                ) : (
                  <span className="badge warn">
                    <TriangleAlert size={12} /> Not found word-for-word
                  </span>
                )}
                {q.page != null && (
                  <button
                    className="badge link"
                    onClick={() => onSource(q.page)}
                  >
                    {Cap(unit)} {q.page} <ArrowRight size={12} />
                  </button>
                )}
              </footer>
            </figure>
          ))}
        </div>
      )}
      <textarea
        aria-label="Your explanation"
        value={text}
        rows={4}
        maxLength={3000}
        placeholder={
          f
            ? "Try again with what you missed…"
            : "In my own words, the idea is…"
        }
        onChange={(e) => setText(e.target.value)}
      />
      <MicButton onText={(t) => setText((x) => (x ? `${x} ${t}` : t))} onError={(e) => setProblem(errorText(e))} />
      {problem && <p className="problem">{problem}</p>}
      <div className="row">
        <button
          className="btn primary"
          disabled={checking || text.trim().split(/\s+/).length < 8}
          onClick={check}
        >
          {checking ? "Checking against the chapter…" : "Check my explanation"}
        </button>
      </div>
    </div>
  );
}

/** The learner's highlights from the pages this concept is taught from. */
function MyHighlights({
  bookId,
  chapter,
  concept,
  notes,
  onSource,
  onAsk,
  onNotes,
  fail,
}: {
  bookId: string;
  chapter: number;
  concept: number;
  /** Annotations on this lesson's own text. */
  notes: Highlight[];
  onSource: (page?: number | null, find?: string) => void;
  onAsk: (passage: string) => void;
  /** Every highlight in the book after a change, so the lesson can refresh its marks. */
  onNotes: (all: Highlight[]) => void;
  fail: (e: unknown) => void;
}) {
  const unit = useContext(Unit);
  const [mine, setMine] = useState<Highlight[]>([]);
  const remove = (h: Highlight) =>
    api.deleteHighlight(bookId, h.id).then((all) => {
      setMine((m) => m.filter((x) => x.id !== h.id));
      onNotes(all);
    }, fail);
  useEffect(() => {
    Promise.all([
      api.highlights(bookId),
      api.conceptPages(bookId, chapter, concept),
    ]).then(
      ([all, span]) =>
        setMine(
          all.filter(
            (h) => !h.lesson && h.page >= span.start && h.page <= span.end,
          ),
        ),
      () => {},
    );
  }, [bookId, chapter, concept]);
  if (mine.length === 0 && notes.length === 0) return null;
  return (
    <section className="block seen">
      <div className="card my-highlights">
        <div className="kicker">Your notes</div>
        {[...notes, ...mine].map((h) => (
          <figure key={h.id} className="hl-item">
            <blockquote>
              <mark>{h.text}</mark>
            </blockquote>
            {h.note && <p className="hl-note">{h.note}</p>}
            <footer>
              {h.lesson ? (
                <span className="badge">In this lesson</span>
              ) : (
                <button className="badge link" onClick={() => onSource(h.page)}>
                  {Cap(unit)} {h.page} <ArrowRight size={12} />
                </button>
              )}
              <button className="badge link" onClick={() => onAsk(h.text)}>
                <MessageCircle size={12} /> Ask about this
              </button>
              <button className="badge link danger" onClick={() => remove(h)} aria-label={`Remove note: ${h.text.slice(0, 60)}`}>
                <Trash2 size={12} /> Remove
              </button>
            </footer>
          </figure>
        ))}
      </div>
    </section>
  );
}

// Read the lesson aloud with the voices built into the system: local, no download.
// ponytail: system voices only; a downloadable neural voice can replace utterance() later.
/** Speak instead of typing, with the speech model picked in Settings > Voice. Hidden without one. */
function MicButton({ onText, onError }: { onText: (text: string) => void; onError: (e: unknown) => void }) {
  const [state, setState] = useState<"idle" | "on" | "busy">("idle");
  const rec = useRef<Awaited<ReturnType<typeof record>> | null>(null);
  useEffect(() => () => rec.current?.cancel(), []);
  if (!voicePrefs().stt) return null;
  const toggle = async () => {
    try {
      if (state === "idle") {
        rec.current = await record();
        setState("on");
      } else if (state === "on" && rec.current) {
        setState("busy");
        const text = await rec.current.stop();
        rec.current = null;
        if (text) onText(text);
        setState("idle");
      }
    } catch (e) {
      rec.current?.cancel();
      rec.current = null;
      setState("idle");
      onError(e);
    }
  };
  return (
    <button
      type="button"
      className={`btn ghost icon-btn mic ${state === "on" ? "recording" : ""}`}
      aria-label={state === "on" ? "Stop and write down what I said" : "Answer by voice"}
      title={state === "on" ? "Stop" : "Answer by voice"}
      disabled={state === "busy"}
      aria-pressed={state === "on"}
      onClick={toggle}
    >
      {state === "busy" ? <Loader2 size={15} className="spin" /> : state === "on" ? <Square size={13} /> : <Mic size={15} />}
    </button>
  );
}

function ListenButton({ round, fail }: { round: number; fail: (e: unknown) => void }) {
  const [on, setOn] = useState(false);
  const halt = useRef<() => void>(() => {});
  const clear = () => document.querySelectorAll(".speaking").forEach((el) => el.classList.remove("speaking"));
  const stop = () => {
    halt.current();
    clear();
    setOn(false);
  };
  useEffect(() => stop, [round]);
  if (!("speechSynthesis" in window) || !voicePrefs().listen) return null;
  const start = () => {
    const parts: [HTMLElement | null, string][] = [
      [null, document.querySelector(".lesson-title")?.textContent ?? ""],
      [null, document.querySelector(".hook")?.textContent ?? ""],
    ];
    document.querySelectorAll<HTMLElement>("[data-block]").forEach((el) => {
      const text = [...el.children]
        .filter((c) => !c.classList.contains("block-tools"))
        .map((c) => (c as HTMLElement).innerText)
        .join("\n");
      parts.push([el, text]);
    });
    narrator.pause();
    setOn(true);
    halt.current = say(
      parts.map(([, t]) => t),
      (i) => {
        clear();
        const el = parts[i][0];
        if (el) {
          el.classList.add("speaking");
          el.scrollIntoView({ behavior: "smooth", block: "center" });
        }
      },
      (error) => {
        clear();
        setOn(false);
        if (error) fail(error);
      },
    );
  };
  return (
    <button className="btn ghost" onClick={on ? stop : start} aria-pressed={on}>
      {on ? <Square size={12} /> : <Volume2 size={13} />}{" "}
      {on ? "Stop" : "Read aloud without saving"}
    </button>
  );
}

export const MASTERY_LABEL: Record<Mastery, string> = {
  unseen: "Not started",
  explored: "Explored, not checked",
  developing: "Developing",
  demonstrated: "Demonstrated",
  review_suggested: "Worth a review",
};

/** What the mastery state rests on, in plain words. */
export function masteryWhy(e: ConceptEvidence): string {
  const parts: string[] = [];
  if (e.read) parts.push("read to the end");
  if (e.quizzes) parts.push(`${e.first_try} of ${e.quizzes} quizzes right first try`);
  const a = e.assessments[e.assessments.length - 1];
  if (a) parts.push(`last check ${a[0]} of ${a[1]} points`);
  const t = e.teach_backs[e.teach_backs.length - 1];
  if (t) parts.push(`teach-back ${t}`);
  if (e.reviews.length) parts.push(`last review ${e.reviews[e.reviews.length - 1] ? "right" : "missed"}`);
  if (e.scenarios?.length) parts.push(`${e.scenarios.filter(Boolean).length} of ${e.scenarios.length} scenarios on the best path`);
  return parts.length ? parts.join(", ") : "no evidence yet";
}

/** M01: an optional, rubric-graded check, separate from the lesson. */
function CheckUnderstanding({
  bookId,
  chapter,
  concept,
  onSource,
}: {
  bookId: string;
  chapter: number;
  concept: number;
  onSource: (page?: number | null, find?: string) => void;
}) {
  const [view, setView] = useState<MasteryView | null>(null);
  const [questions, setQuestions] = useState<RubricQuestion[] | null>(null);
  const [answers, setAnswers] = useState<string[]>([]);
  const [graded, setGraded] = useState<Graded | null>(null);
  const [busy, setBusy] = useState<"writing" | "grading" | null>(null);
  const [problem, setProblem] = useState<string | null>(null);

  const load = () => api.conceptMastery(bookId, chapter, concept).then(setView, () => {});
  useEffect(() => {
    load();
  }, [bookId, chapter, concept]);

  const run = async (step: "writing" | "grading", f: () => Promise<void>) => {
    setBusy(step);
    setProblem(null);
    try {
      await f();
    } catch (e) {
      setProblem(errorText(e));
    } finally {
      setBusy(null);
    }
  };
  const start = () =>
    run("writing", async () => {
      const qs = await api.startAssessment(bookId, chapter, concept);
      setQuestions(qs);
      setAnswers(qs.map(() => ""));
      setGraded(null);
    });
  const grade = () =>
    run("grading", async () => {
      setGraded(await api.gradeAssessment(bookId, chapter, concept, questions!, answers));
      load();
    });

  const kind = { explain: "Explain", apply: "Apply it", scenario: "Scenario" };
  return (
    <div className="card check">
      <div className="kicker">Check your understanding (optional)</div>
      {view && (
        <p className={`mastery-state ${view.state}`}>
          <strong>{MASTERY_LABEL[view.state]}</strong>
          <span className="muted"> · {masteryWhy(view.evidence)}</span>
        </p>
      )}
      {!questions && (
        <>
          <p className="muted">
            Three open questions graded point by point against the chapter. Reading counts as explored; only a
            check like this (or quizzes plus a solid teach-back) counts as demonstrated.
          </p>
          <button className="btn" onClick={start} disabled={!!busy}>
            {busy === "writing" ? "Writing questions…" : "Start a check"}
          </button>
        </>
      )}
      {questions?.map((q, i) => (
        <div className="check-q" key={i}>
          <div className="kicker">{kind[q.kind]}</div>
          <p>{q.question}</p>
          {graded ? (
            <>
              <blockquote className="eb-yours">{answers[i] || "No answer."}</blockquote>
              <ul className="rubric">
                {q.rubric.map((p, j) => {
                  const g = graded.judgements[i]?.[j];
                  return (
                    <li key={j} className={g?.met ? "met" : "unmet"}>
                      {g?.met ? <Check size={13} strokeWidth={3} /> : <CircleDashed size={13} />} {p.point}
                      {g?.why && <span className="muted"> {g.why}</span>}
                      {p.evidence.map((e, k) => (
                        <button key={k} className="badge source" onClick={() => onSource(e.page, e.text)}>
                          Page {e.page ?? "?"}
                        </button>
                      ))}
                    </li>
                  );
                })}
              </ul>
            </>
          ) : (
            <textarea
              value={answers[i] ?? ""}
              rows={3}
              maxLength={3000}
              onChange={(e) => setAnswers(answers.map((a, k) => (k === i ? e.target.value : a)))}
              aria-label={q.question}
            />
          )}
        </div>
      ))}
      {questions && !graded && (
        <button className="btn" onClick={grade} disabled={!!busy || answers.every((a) => !a.trim())}>
          {busy === "grading" ? "Grading…" : "Grade my answers"}
        </button>
      )}
      {graded && (
        <div role="status">
          <p>
            <strong>
              {graded.met} of {graded.total} points
            </strong>{" "}
            · now {MASTERY_LABEL[graded.state].toLowerCase()}
          </p>
          <button className="btn ghost" onClick={start} disabled={!!busy}>
            {busy === "writing" ? "Writing questions…" : "Retest with new questions"}
          </button>
        </div>
      )}
      {problem && <p className="error">{problem}</p>}
    </div>
  );
}
