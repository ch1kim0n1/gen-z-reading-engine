// A "?" next to a thing: hover, focus or press it for a short animated guide.
import * as Tooltip from "@radix-ui/react-tooltip";
import { MousePointerClick } from "lucide-react";
import { useEffect, useState } from "react";
import { COMPUTER } from "./os";

/** Each step is what to do and, where there is one, the label of the button to press. */
type Guide = { title: string; steps: [string, string?][]; best: string };

const GUIDES = {
  library: {
    title: "Your library",
    steps: [["Connect an AI first", "Settings"], ["Add a PDF or EPUB", "+ Add a book"], ["Click the book's cover to open it"]],
    best: "Start with one nonfiction book you actually want to learn.",
  },
  chapter: {
    title: "Turn a chapter into lessons",
    steps: [["Pick a chapter on the left"], ["Let the AI split it into concepts", "Map the concepts"], ["Click a concept to read its lesson"]],
    best: "Go in order. Later concepts build on earlier ones.",
  },
  comic: {
    title: "Turn this concept into a comic",
    steps: [["Write the story", "Plan a storyboard"], ["Read it, then accept it. Panels can be edited afterwards", "Approve storyboard"], ["Connect a drawing engine once", "Set up drawing"], ["Draw the manga pages", "Draw with"]],
    best: "Fix the dialogue before drawing. Redrawing a page takes time.",
  },
  explain: {
    title: "Explain it back",
    steps: [["Close the lesson in your head and type the idea in your own words"], ["Get what you missed", "Check my explanation"]],
    best: "Explain it as if to a friend. Copying sentences from the lesson teaches nothing.",
  },
  check: {
    title: "Check your understanding",
    steps: [["Ask for three open questions", "Start a check"], ["Answer each in a few sentences"], ["Read what each point needed, with its page"]],
    best: "Wait a day after reading before you take it.",
  },
  audiobook: {
    title: "Listen to this book",
    steps: [["Choose who reads and try the voice", "Hear it"], ["Make audio for a chapter, or everything", "Make the whole audiobook"], [`Keep the files on your ${COMPUTER}`, "Save as files"]],
    best: "Make one chapter first to see if you like the voice.",
  },
  paths: {
    title: "Learning paths",
    steps: [["Map a few chapters in your books"], ["Type what you want to be able to do"], ["Get the concepts in order", "Build path"]],
    best: "Name a skill, like \"negotiate a raise\", not a topic.",
  },
  knowledge: {
    title: "What you know",
    steps: [["Read lessons and take their checks"], ["See what counts as demonstrated here"], ["Repeat what you missed", "Review now"]],
    best: "Do the reviews when they come due.",
  },
  stats: {
    title: "Your stats",
    steps: [["Read a lesson"], ["Answer its quiz"], ["Watch your progress by book here"]],
    best: "First-try answers say more than the number of pages read.",
  },
  notebook: {
    title: "Notebook",
    steps: [["Select text while reading", "Highlight"], ["Start a note here", "New note"]],
    best: "Write one line on why a highlight matters.",
  },
  across: {
    title: "Compare your books",
    steps: [["Add two or more books"], ["Map a chapter in each", "Map the concepts"], ["Find where they agree and differ", "Find shared ideas"]],
    best: "Pick books on the same subject.",
  },
  ai: {
    title: "Connect an AI",
    steps: [["Pick where the AI runs"], ["Cloud: paste your provider key, then set a spending limit above 0 under", "Advanced: model, endpoint, prices, spending limit"], ["On this computer: download a model in Models"], ["Keep your choice", "Save"]],
    best: "A cloud model writes better lessons. A local one keeps everything on your computer.",
  },
  manga: {
    title: "Set up drawing",
    steps: [["Use your ChatGPT plan", "Connect Codex"], ["Or choose OpenAI API key, paste it, set a spending limit and press", "Save and use OpenAI"], ["Close Settings and draw from the comic card", "Draw with"]],
    best: "Codex has no separate charge. A key is billed per page.",
  },
} satisfies Record<string, Guide>;

// Saving audio as files is offered on a Mac and on Windows.
if (!/Mac|Windows/.test(navigator.userAgent)) GUIDES.audiobook.steps.pop();

export default function Help({ of }: { of: keyof typeof GUIDES }) {
  const guide: Guide = GUIDES[of];
  const [open, setOpen] = useState(false);
  return (
    <Tooltip.Root open={open} onOpenChange={setOpen} delayDuration={100}>
      <Tooltip.Trigger asChild>
        <button
          type="button"
          className="help-dot"
          aria-label={`Help: ${guide.title}`}
          // A press keeps it open for touch and for anyone who does not hover.
          onClick={(e) => (e.preventDefault(), e.stopPropagation(), setOpen(true))}
        >
          ?
        </button>
      </Tooltip.Trigger>
      <Tooltip.Portal>
        <Tooltip.Content className="help-pop" sideOffset={8} collisionPadding={12}>
          <Steps guide={guide} />
        </Tooltip.Content>
      </Tooltip.Portal>
    </Tooltip.Root>
  );
}

/** The steps light up one after another, and the button of the lit one is pressed by a pointer. */
function Steps({ guide }: { guide: Guide }) {
  const [at, setAt] = useState(0);
  const still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  useEffect(() => {
    if (still) return;
    const t = setInterval(() => setAt((n) => (n + 1) % guide.steps.length), 1800);
    return () => clearInterval(t);
  }, [guide, still]);
  return (
    <>
      <strong>{guide.title}</strong>
      <ol>
        {guide.steps.map(([text, button], i) => (
          <li key={text} className={still || i === at ? "on" : ""}>
            {text}
            {button && (
              <span className="help-button">
                {button}
                {!still && i === at && <MousePointerClick size={14} aria-hidden />}
              </span>
            )}
          </li>
        ))}
      </ol>
      <p>Best results: {guide.best}</p>
    </>
  );
}
