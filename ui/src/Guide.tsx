import { useEffect, useRef, useState, type ReactNode } from "react";
import * as Dialog from "@radix-ui/react-dialog";
import { AnimatePresence, motion } from "motion/react";
import { Check, Cloud, Laptop } from "lucide-react";
import { api, errorText } from "./api";
import { useFocusBack } from "./Comfort";
import { reducedMotion } from "./Play";
import markSvg from "./assets/brand/mark.svg?raw";
import SampleLesson from "./Sample";
import { COMPUTER } from "./os";

/*
 * First run (UX22): what the app does, where the AI runs, the first book. One picture runs
 * through all five steps. Its nine marks start as stars, become lines on a page, then a map
 * of ideas, then a lesson, then the text on its way to the AI.
 */

const SEEN = "guideSeen";
export const guideSeen = () => localStorage.getItem(SEEN) === "1";

type Where = "local" | "cloud";
type Mark = { x: number; y: number; w: number; h: number; tone: "star" | "line" | "node" | "gold" };
const dot = (x: number, y: number, r: number, tone: Mark["tone"]): Mark => ({ x: x - r, y: y - r, w: 2 * r, h: 2 * r, tone });
const bar = (x: number, y: number, w: number, tone: Mark["tone"], h = 8): Mark => ({ x, y, w, h, tone });

// Nine marks in every picture, in the same order, so each one can be followed from step to step.
const STARS = [[70, 90], [148, 44], [330, 70], [372, 168], [352, 320], [252, 378], [112, 352], [44, 250], [290, 24]].map(([x, y], i) => dot(x, y, 3 + (i % 3), "star"));
const PAGE = [150, 112, 158, 136, 160, 98, 150, 140, 84].map((w, i) => bar(130, 104 + i * 26, w, "line"));
const MAP_AT = [[210, 66], [112, 136], [308, 130], [62, 232], [166, 226], [262, 216], [358, 238], [136, 330], [290, 326]];
const MAP_LINKS = [[0, 1], [0, 2], [1, 3], [1, 4], [2, 5], [2, 6], [4, 7], [5, 8], [4, 5]];
const MAP = MAP_AT.map(([x, y], i) => dot(x, y, i ? 11 : 16, i ? "node" : "gold"));
const LESSON = [
  dot(118, 122, 17, "node"), dot(210, 122, 17, "node"), dot(302, 122, 17, "gold"),
  bar(96, 184, 228, "line"), bar(96, 204, 204, "line"), bar(96, 224, 150, "line"),
  bar(112, 268, 190, "gold"), bar(112, 288, 136, "gold"), bar(324, 330, 40, "gold", 5),
];
/** Where a line starts before it is drawn; with reduced motion it is there at once. */
const DRAWN = () => (reducedMotion() ? (false as const) : { pathLength: 0 });
/** The text leaves the book for the AI: across this computer, or out of it to a provider. */
function sent(where: Where | null): Mark[] {
  return Array.from({ length: 9 }, (_, i) => {
    const cloud = where ? where === "cloud" : i % 2 === 1;
    const t = (i + 1) / 10;
    return cloud ? dot(130 + t * 160, 246 - t * 150, 4, "gold") : dot(140 + t * 150, 268, 4, "node");
  });
}
const SHELF: Mark[] = [
  bar(183, 211, 54, "gold", 6), { x: 207, y: 187, w: 6, h: 54, tone: "gold" },
  ...[[92, 96], [142, 58], [286, 52], [340, 110], [70, 190], [356, 208], [214, 32]].map(([x, y]) => dot(x, y, 3, "star")),
];

const TITLES = ["Welcome to Reading Engine", "A chapter becomes a map", "Each idea becomes a lesson", "Choose where the AI runs", "Add a book"];

export default function Guide({ onSettings, onAdd, onClose }: {
  onSettings: (local: boolean) => void;
  onAdd: () => Promise<boolean> | boolean | void;
  onClose: () => void;
}) {
  const focusBack = useFocusBack();
  const [step, setStep] = useState(0);
  const [mapped, setMapped] = useState(false);
  const [where, setWhere] = useState<Where | null>(null);
  const [ready, setReady] = useState<Where | null>(null);
  const [problem, setProblem] = useState<{ text: string; retry?: () => void } | null>(null);
  const [sample, setSample] = useState(false);
  const [choosing, setChoosing] = useState(false);
  const heading = useRef<HTMLHeadingElement>(null);

  // Step 2 shows the page first, then lifts its lines into the map.
  useEffect(() => {
    setMapped(false);
    if (step !== 1) return;
    const t = setTimeout(() => setMapped(true), reducedMotion() ? 0 : 1300);
    return () => clearTimeout(t);
  }, [step]);

  // Which AI is set up already, looked up on its step and again when Settings closes.
  useEffect(() => {
    if (step !== 3) return;
    let live = true;
    const look = async () => {
      const s = await api.getSettings();
      const cloud = !s.local_model && !!s.base_url && !!s.budget_usd && (await api.providerKey(s.base_url)).saved;
      if (live) {
        setReady(s.local_model ? "local" : cloud ? "cloud" : null);
        setProblem(null);
      }
    };
    const run = () => {
      setProblem(null);
      void look().catch((e) => {
        if (live) setProblem({ text: `Could not check your AI setup. ${errorText(e)}`, retry: run });
      });
    };
    run();
    window.addEventListener("settings-closed", run);
    return () => {
      live = false;
      window.removeEventListener("settings-closed", run);
    };
  }, [step]);

  const close = () => {
    localStorage.setItem(SEEN, "1");
    setProblem(null);
    onClose();
  };
  const go = (to: number) => {
    setProblem(null);
    setStep(to);
    // Read the new step from its title, also with a screen reader.
    requestAnimationFrame(() => heading.current?.focus());
  };
  const openGutenberg = () => {
    setProblem(null);
    void api.openPage("https://www.gutenberg.org/").catch((e) =>
      setProblem({ text: `Could not open the Project Gutenberg page. ${errorText(e)}`, retry: openGutenberg }),
    );
  };
  const chooseBook = async () => {
    if (choosing) return;
    setChoosing(true);
    try {
      const opened = await onAdd();
      if (opened !== false) close();
    } catch (e) {
      setProblem({ text: errorText(e) });
    } finally {
      setChoosing(false);
    }
  };
  const shown = where ?? ready;
  const marks = [STARS, mapped ? MAP : PAGE, LESSON, sent(shown), SHELF][step];
  const last = step === TITLES.length - 1;

  if (sample) return <SampleLesson onClose={() => setSample(false)} />;

  return (
    <Dialog.Root open onOpenChange={(open) => !open && close()}>
      <Dialog.Portal>
        <Dialog.Overlay className="overlay guide-overlay">
          <Dialog.Content
            className="modal guide"
            aria-describedby={undefined}
            onCloseAutoFocus={focusBack}
            onOpenAutoFocus={(e) => (e.preventDefault(), heading.current?.focus())}
            // A stray click beside the guide should not end it.
            onInteractOutside={(e) => e.preventDefault()}
          >
            <div className="guide-picture" aria-hidden>
              <svg viewBox="0 0 420 420">
                <AnimatePresence>
                  <Scene key={`${step}${mapped}`}>
                    {step === 0 && <WelcomeBook />}
                    {step === 1 && !mapped && <rect className="paper" x={102} y={66} width={216} height={290} rx={4} />}
                    {step === 1 && mapped && MAP_LINKS.map(([a, b], i) => (
                      <motion.line
                        key={i}
                        className="guide-link"
                        x1={MAP_AT[a][0]} y1={MAP_AT[a][1]} x2={MAP_AT[b][0]} y2={MAP_AT[b][1]}
                        initial={DRAWN()} animate={{ pathLength: 1 }} transition={{ delay: 0.5 + i * 0.07, duration: 0.4 }}
                      />
                    ))}
                    {step === 2 && (
                      <>
                        <rect className="paper" x={66} y={66} width={288} height={250} rx={8} />
                        <path className="guide-link" d="M135 122H193M227 122H285" />
                        <path className="guide-quote" d="M98 262V302" />
                        <motion.path
                          className="guide-link gold"
                          d="M302 278H344V318"
                          initial={DRAWN()} animate={{ pathLength: 1 }} transition={{ delay: 0.7, duration: 0.5 }}
                        />
                        <rect className="paper" x={308} y={318} width={72} height={84} rx={3} />
                        <text x={344} y={384} textAnchor="middle">p. 42</text>
                      </>
                    )}
                    {step === 3 && (
                      <>
                        <rect className={`guide-zone ${shown === "local" ? "on" : ""}`} x={36} y={186} width={348} height={166} rx={12} />
                        <text x={210} y={340} textAnchor="middle">This computer</text>
                        <rect className="paper" x={76} y={228} width={56} height={76} rx={3} />
                        <path className="guide-link" d="M88 246H120M88 258H114M88 270H120" />
                        <rect className={`guide-zone ${shown === "local" ? "on" : ""}`} x={292} y={240} width={56} height={56} rx={8} />
                        <text x={320} y={273} textAnchor="middle">AI</text>
                        <path className={`guide-zone ${shown === "cloud" ? "on" : ""}`} d="M276 96a26 26 0 0 1 4-51a38 38 0 0 1 72 5a24 24 0 0 1 0 46Z" />
                        <text x={316} y={80} textAnchor="middle">AI</text>
                      </>
                    )}
                    {step === 4 && (
                      <>
                        <rect className="guide-slot" x={150} y={128} width={120} height={172} rx={3} />
                        <path className="guide-link" d="M50 302H370" />
                      </>
                    )}
                  </Scene>
                </AnimatePresence>
                {marks.map((m, i) => (
                  <motion.rect
                    key={i}
                    className={`mark ${m.tone}`}
                    initial={false}
                    animate={{ x: m.x, y: m.y, width: m.w, height: m.h, rx: Math.min(m.w, m.h) / 2 }}
                    transition={reducedMotion() ? { duration: 0 } : { duration: 0.7, delay: i * 0.035, ease: [0.4, 0.14, 0.3, 1] }}
                  />
                ))}
              </svg>
            </div>

            <div className="guide-side">
              <div className="guide-text">
                <p className="guide-count" aria-live="polite">Step {step + 1} of {TITLES.length}</p>
                <Dialog.Title ref={heading} tabIndex={-1}>{TITLES[step]}</Dialog.Title>
                {step === 0 && (
                  <>
                    <p>Add a nonfiction book. The app turns its chapters into short lessons, with diagrams, questions and quotes you can check against the page.</p>
                    <p>Your library is kept on this computer. There is no account.</p>
                    <div className="row">
                      <button className="btn" onClick={() => setSample(true)}>Try a sample lesson</button>
                    </div>
                  </>
                )}
                {step === 1 && <p>The AI reads a chapter and picks out its main ideas. You see how they connect before you start, and you can begin with any of them.</p>}
                {step === 2 && (
                  <>
                    <p>You step through a diagram, answer questions as you go and read the author's own words. Each quote opens the page it came from.</p>
                    <div className="row">
                      <button className="btn" onClick={() => setSample(true)}>Try a sample lesson</button>
                    </div>
                  </>
                )}
                {step === 3 && (
                  <>
                    <Choice
                      icon={<Laptop size={18} />} name="On this computer" done={ready === "local"}
                      onShow={(on) => setWhere(on ? "local" : null)} onClick={() => onSettings(true)}
                    >
                      Free, private and works offline. You download a model once: 2.4 GB for Qwen3 4B, 4.8 GB for Qwen3 8B, up to 17 GB for larger ones. It needs 8 to 32 GB of memory, and lessons are slower and simpler. Nothing from your book leaves this {COMPUTER}.
                    </Choice>
                    <Choice
                      icon={<Cloud size={18} />} name="Cloud provider" done={ready === "cloud"}
                      onShow={(on) => setWhere(on ? "cloud" : null)} onClick={() => onSettings(false)}
                    >
                      Clearer lessons, faster. You paste an API key and pay the provider, often a few cents a chapter. You set a spending limit in Settings. Text from your book is sent to it.
                    </Choice>
                    <p className="guide-note">You can do this later in Settings. Reading a book needs no AI, and the sample lesson works offline.</p>
                  </>
                )}
                {last && (
                  <>
                    <p>Pick a PDF or an EPUB. Scanned pages work too: the text is recognized on this computer.</p>
                    <p>
                      No book at hand?{" "}
                      <button className="link-btn" onClick={openGutenberg}>
                        Project Gutenberg
                      </button>{" "}
                      has free ones as EPUB.
                    </p>
                  </>
                )}
              </div>
              {problem && (
                <div className="guide-problem" role="alert">
                  <p>{problem.text}</p>
                  <div className="guide-problem-actions">
                    {problem.retry && (
                      <button className="btn" onClick={() => { setProblem(null); problem.retry?.(); }}>
                        Try again
                      </button>
                    )}
                    <button className="btn ghost" onClick={() => setProblem(null)}>
                      Dismiss
                    </button>
                  </div>
                </div>
              )}
              <div className="guide-actions">
                {step > 0 ? <button className="btn ghost" onClick={() => go(step - 1)}>Back</button> : <button className="btn ghost" onClick={close}>Skip</button>}
                <span className="spacer" />
                {last && <button className="btn" onClick={close}>Not now</button>}
                {last ? (
                  <button className="btn primary" aria-disabled={choosing} onClick={chooseBook}>{choosing ? "Adding your book…" : "Choose a book"}</button>
                ) : (
                  // On the AI step the two choices are the main action until one is ready.
                  <button className={`btn ${step === 3 && !ready ? "" : "primary"}`} onClick={() => go(step + 1)}>{step === 3 && !ready ? "Set up later" : "Next"}</button>
                )}
              </div>
            </div>
          </Dialog.Content>
        </Dialog.Overlay>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

function Scene({ children }: { children: ReactNode }) {
  return (
    <motion.g initial={{ opacity: 0 }} animate={{ opacity: 1, transition: { delay: 0.25, duration: 0.4 } }} exit={{ opacity: 0, transition: { duration: 0.15 } }}>
      {children}
    </motion.g>
  );
}

/** The app's own mark, with its orbit drawn once around it. */
function WelcomeBook() {
  return (
    <>
      <motion.ellipse
        className="guide-link" cx={210} cy={210} rx={178} ry={64} transform="rotate(-22 210 210)"
        initial={DRAWN()} animate={{ pathLength: 1 }} transition={{ duration: 1.4, ease: [0.4, 0.14, 0.3, 1] }}
      />
      <g dangerouslySetInnerHTML={{ __html: markSvg.replace("<svg", '<svg x="115" y="115" width="190" height="190"') }} />
    </>
  );
}

function Choice({ icon, name, done, children, onShow, onClick }: {
  icon: ReactNode;
  name: string;
  done: boolean;
  children: ReactNode;
  onShow: (on: boolean) => void;
  onClick: () => void;
}) {
  return (
    <button
      className={`guide-choice ${done ? "on" : ""}`}
      onClick={onClick}
      onMouseEnter={() => onShow(true)}
      onMouseLeave={() => onShow(false)}
      onFocus={() => onShow(true)}
      onBlur={() => onShow(false)}
    >
      {icon}
      <span>
        <strong>{name}{done && <span className="saved"><Check size={12} strokeWidth={3} /> Ready</span>}</strong>
        <span>{children}</span>
      </span>
    </button>
  );
}
