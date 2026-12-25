import { useCallback, useEffect, useRef, useState } from "react";
// Typed wrappers over the Rust commands in crates/desktop/src/main.rs.
import { invoke as call } from "@tauri-apps/api/core";

/** What the app answers when a book was removed while something was made for
 * it (same words in main.rs). The page that asked is often closed by then, so
 * `App` shows it. */
export const BOOK_GONE = "This book is no longer in your library, so what was made for it wasn't kept.";
/** Where and when the app answered an error in this window, also for work in the background, for a problem report (ADR 0021).
 * Not the words: a provider's error can quote a key, a model or book text. Kept in memory only. */
export type Failure = { command: string; at: string };
const failures: Failure[] = [];
const invoke = <T>(command: string, args?: Record<string, unknown>): Promise<T> =>
  call<T>(command, args).catch((e) => {
    if (e === BOOK_GONE) window.dispatchEvent(new Event("book-gone"));
    failures.push({ command, at: new Date().toLocaleString() });
    failures.splice(0, failures.length - 20);
    throw e;
  });
export type TesterStep = "book" | "lesson" | "source" | "question" | "return";
export type TesterPath = { testing: boolean; steps: { step: TesterStep; label: string; done: string | null }[] };
/** What the alpha stats count (crates/desktop/src/alpha_stats.rs): the steps, and these. */
export type TesterEvent = TesterStep | "session" | "minute" | "finished" | "right" | "wrong";
export type TesterDay = {
  sessions: number;
  minutes: number;
  books: number;
  lessons: number;
  citations: number;
  questions: number;
  returns: number;
  finished: number;
  right: number;
  wrong: number;
};
/** The learner's date, YYYY-MM-DD. */
const today = () => new Date().toLocaleDateString("en-CA");

export type StudyCondition = "reading" | "summary" | "lesson";
export type StudyQuestion = { kind: "choice" | "written"; prompt: string; options: string[] };
export type StudyAnswer = number | string;
export type StudyRun = {
  chapter: string;
  title: string;
  condition: StudyCondition;
  book_chapter: number | null;
  minutes: number;
  questions: StudyQuestion[];
  summary: string[];
  scores: [[number, number], [number, number]] | null;
} & (
  | { phase: "locked"; opens: string | null }
  | { phase: "before" | "studying" | "after" | "complete" | "missed" }
  | { phase: "waiting"; opens: string }
  | { phase: "later"; until: string }
);
export type StudyView = {
  testing: boolean;
  tester: number | null;
  book_id: string | null;
  runs: StudyRun[];
  preference: string | null;
  preference_given: boolean;
};

export type TesterStats = {
  testing: boolean;
  journey: { step: TesterStep; label: string; minutes: number | null }[];
  days: [string, TesterDay][];
  total: TesterDay;
  ai: {
    task: string;
    label: string;
    local: boolean;
    model: string;
    runs: number;
    seconds: number;
    p95_seconds: number;
    failed: number;
    cost_microusd: number;
    tokens_per_second: number | null;
    memory_mb: number | null;
  }[];
  first_lesson_seconds: number | null;
  peak_memory_mb: number | null;
  library_bytes: number | null;
  hardware: { chip: string; memory_gb: number };
  visual_in: number[];
  visual_out: number[];
};
/** Something the alpha counts happened. Kept on this computer; a failure to note it is not the learner's problem, so it is not shown. */
const noted = <T>(event: TesterEvent, result: T): T => {
  // The learner's own date: "a later day" means theirs. en-CA writes it as 2026-12-20.
  call("tester_event", { event, day: new Date().toLocaleDateString("en-CA") }).catch(() => {});
  return result;
};
/** The learner may have left and opened the page again while the AI worked:
 * the page that is open now listens for this and loads what was saved. */
const announce = <T>(event: "paths-saved" | "comparison-saved", result: T): T => {
  window.dispatchEvent(new Event(event));
  return result;
};

export type BookFormat = "pdf" | "epub";
export type BookCard = {
  id: string;
  title: string;
  creators: string[];
  pages: number;
  format: BookFormat;
  started: boolean;
  finished: boolean;
  /** Share of concepts complete, 0 to 1. */
  progress: number;
  /** Concepts complete, and in the book (estimated while chapters are unmapped; 0 = none mapped). */
  passed: number;
  concepts: number;
  estimated: boolean;
  /** A scanned book whose pages OCR is still reading: [done, total]. */
  scanning?: [number, number] | null;
  /** Set on import when the same file was already in the library. */
  duplicate?: boolean;
  collections: string[];
  tags: string[];
  /** Other editions of the same work in the library. */
  editions: number;
  /** The original file was removed; lessons, notes and text were kept. */
  source_removed: boolean;
};
export type Organization = {
  collections: string[];
  tags: string[];
  all_collections: string[];
  all_tags: string[];
  editions: { id: string; format: BookFormat; pages: number }[];
};
export type SearchResults = {
  results: { book_id: string; book_title: string; page: number; kind: "page" | "note" | "lesson"; snippet: string; lesson?: [number, number, boolean] }[];
  /** Search by meaning ran too. */
  meaning: boolean;
};
export type Note = {
  /** Empty until saved. */
  id: string;
  title: string;
  body: string;
  sources: { book_id: string; page: number }[];
  updated_at: string;
};
export type Marked = { book_id: string; book_title: string; page: number; text: string; note: string };
export type SearchAnswer = {
  answer: Answer;
  /** A quote's page is its number here, from 1. */
  sources: { book_id: string; book_title: string; page: number }[];
};
export type LinkKind = "agrees" | "disagrees" | "builds_on" | "example_of";
export type ConceptRef = {
  id: string;
  book_id: string;
  book_title: string;
  chapter: number;
  concept: number;
  chapter_title: string;
  title: string;
  why: string;
  /** The chapter's pages, 1-based. */
  pages: [number, number];
};
export type GraphView = {
  books: [string, string][];
  ideas: { id: string; name: string; members: [ConceptRef, string][] }[];
  links: { id: string; from: ConceptRef; to: ConceptRef; kind: LinkKind; why: string; by: "ai" | "you"; at: string }[];
  concepts: ConceptRef[];
  history: { at: string; by: "ai" | "you"; what: string }[];
};
export type GraphEdit =
  | { op: "add_link"; from: string; to: string; kind: LinkKind; why: string }
  | { op: "edit_link"; id: string; kind: LinkKind; why: string }
  | { op: "remove_link"; id: string }
  | { op: "split"; idea: string; concept: string }
  | { op: "rename"; idea: string; name: string }
  | { op: "merge"; idea: string; into: string };
export type RemovalPreview = {
  lessons: number;
  highlights: number;
  questions: number;
  passed: number;
  drawings: number;
  recordings: number;
  editions: number;
};
export type ChapterView = {
  index: number;
  title: string;
  start_page: number;
  end_page: number;
  mapped: boolean;
  concepts: number;
  teachable: boolean;
};
export type Outline = {
  id: string;
  title: string;
  creators: string[];
  format: BookFormat;
  /** The book came without its text: only what was made from it is here. */
  text_gone: boolean;
  chapters: ChapterView[];
};
export type SourcePage = { page: number; text: string };
export type Concept = { title: string; why: string; difficulty: number };
export type ChapterPlan = { summary: string; concepts: Concept[] };

export type NodeKind = "step" | "start" | "end" | "decision";
export type DiagramNode = { id: string; label: string; detail: string; kind?: NodeKind };
export type DiagramEdge = { from: string; to: string; label: string };
/** Exact words from the chapter that back a claim, and the page they are on (verified in Rust). */
export type Evidence = { text: string; page?: number | null };
export type Mastery = "unseen" | "explored" | "developing" | "demonstrated" | "review_suggested";
export type RubricQuestion = { kind: "explain" | "apply" | "scenario"; question: string; rubric: { point: string; evidence: Evidence[] }[] };
export type Judgement = { met: boolean; why: string };
export type ConceptEvidence = { read: boolean; quizzes: number; first_try: number; assessments: [number, number][]; teach_backs: string[]; reviews: boolean[]; misconceptions: string[]; scenarios?: boolean[] };
export type Arm = "adaptive" | "standard";
export type ConceptState = { id: string; book_id: string; book_title: string; chapter: number; index: number; title: string; mastery: Mastery };
export type KnowledgeView = {
  concepts: ConceptState[];
  missing: { topic: string; why: string; path: string }[];
  next: { concept: ConceptState; reasons: string[] }[];
};
export type ArmSummary = { concepts: number; read: number; checked: number; check_share: number | null; reviews: [number, number] };
export type EvaluationView = {
  on: boolean;
  evaluation: { adaptive: ArmSummary; standard: ArmSummary; difference: number | null; margin: number | null; verdict: string };
};
export type MasteryView = { state: Mastery; arm?: Arm | null; evidence: ConceptEvidence; assessments: { at: string; item: { kind: "assessment"; questions: RubricQuestion[]; answers: string[]; judgements: Judgement[][] } }[] };
export type Graded = { judgements: Judgement[][]; met: number; total: number; state: Mastery };
export type PathStepView = {
  concept: string;
  reason: string;
  skipped: boolean;
  /** No longer in the library (book or chapter map removed). */
  gone: boolean;
  book_id: string;
  book_title: string;
  chapter: number;
  index: number;
  title: string;
  mastery: Mastery;
};
export type LearningPath = {
  id: string;
  name: string;
  objective: string;
  parent: string | null;
  at: string;
  missing: { topic: string; why: string; books: { title: string; author: string }[] }[];
  steps: PathStepView[];
  /** [step, prerequisite placed after it], by title. */
  problems: [string, string][];
  next: string | null;
  done: number;
  active: number;
  /** M04: what stands between you and the objective, by kind, with the evidence. */
  gaps: Gap[];
};
export type GapKind = "missing_source" | "prerequisite" | "unassessed" | "weakness";
/** `subject` is a concept id, or the topic for a missing source. */
export type Gap = { kind: GapKind; subject: string; why: string; benefit: string };
export type PathEdit =
  | { kind: "order"; concepts: string[] }
  | { kind: "skip"; concept: string; skipped: boolean }
  | { kind: "remove"; concept: string }
  | { kind: "reset" }
  | { kind: "branch" }
  | { kind: "rename"; name: string }
  | { kind: "open"; concept: string }
  | { kind: "delete" };
export type Side = "left" | "even" | "right";
/** A quantity the learner changes with a slider. */
export type Control = { id: string; label: string; min: number; max: number; value?: number | null; unit?: string };
/** Arithmetic over controls, evaluated by formula.ts; never run as code. */
export type Formula = { id: string; label: string; expr: string; unit?: string };
export type ScenarioChoice = { label: string; outcome: string; best: boolean; next?: string | null; evidence?: Evidence[] };
export type ScenarioStep = { id: string; situation: string; choices: ScenarioChoice[] };
export type TimelineEvent = { when: string; what: string; period?: string; evidence?: Evidence[] };
export type Block =
  | { type: "explain"; title: string; paragraphs: string[]; /** The phrase the learner went deeper on or didn't get. */ asked?: string | null; /** Set when this is an accepted chat answer. */ question?: string | null; evidence?: Evidence[]; corrected?: boolean }
  | { type: "key_idea"; text: string; evidence?: Evidence[]; corrected?: boolean }
  | { type: "analogy"; text: string }
  | { type: "diagram"; title: string; nodes: DiagramNode[]; edges: DiagramEdge[]; evidence?: Evidence[] }
  | { type: "balance"; title: string; left: string; right: string; factors: { label: string; side: Side }[] }
  | { type: "dial"; title: string; input: string; low: string; high: string; stages: { label: string; detail: string }[] }
  | {
      type: "scene";
      title: string;
      caption?: string;
      controls: { id: string; label: string; min: number; max: number; value?: number | null; unit?: string }[];
      values: { id: string; label: string; expr: string; unit?: string }[];
      marks: { kind: "count" | "meter" | "plot"; value: string; label?: string; glyph?: import("./Glyphs").GlyphName; per?: number; max?: number; x?: string }[];
      notes: { value: string; below?: number; above?: number; text: string }[];
    }
  | { type: "plot"; title: string; caption?: string; x: Control; params: Control[]; curves: Formula[]; evidence?: Evidence[] }
  | { type: "equation"; title: string; caption?: string; inputs: Control[]; result: Formula; evidence?: Evidence[] }
  | { type: "steps"; title: string; steps: { title: string; detail: string }[] }
  | { type: "compare"; title: string; columns: string[]; rows: { label: string; cells: string[] }[] }
  | { type: "timeline"; title: string; events: TimelineEvent[] }
  | { type: "quote"; text: string; page: number | null; verified: boolean }
  | { type: "quiz"; question: string; options: string[]; answer: number; explanation: string; stale?: boolean }
  | { type: "flashcards"; cards: { front: string; back: string }[]; stale?: boolean }
  | { type: "scenario"; situation: string; choices: ScenarioChoice[]; steps?: ScenarioStep[]; stale?: boolean }
  | { type: "counterpoint"; claim: string; page: number | null; counter: string };

/** Blocks the learner can ask to make simpler or go deeper. */
export const REWRITABLE = ["explain", "key_idea", "analogy", "steps", "compare"];

export type Quote = { text: string; page: number | null; verified: boolean };
export type Feedback = {
  verdict: "solid" | "partial" | "off";
  got: string[];
  missed: string[];
  wrong: string[];
  quotes: Quote[];
};
export type ExplainRecord = { explanation: string; feedback: Feedback; at: string };
export type ReviewCard = {
  book_id: string;
  book_title: string;
  chapter: number;
  concept: number;
  concept_title: string;
  question: string;
  options: string[];
  answer: number;
  explanation: string;
};
export type BookMap = {
  chapters: [number, string][];
  nodes: { id: string; chapter: number; concept: number; title: string; why: string }[];
  links: { from: string; to: string; why: string }[];
  stale: boolean;
};
/** How a world is drawn (crates/desktop/src/planet.rs). `mastery` is the learning claim; `stage` is only the look. */
export type PlanetFamily = "technological" | "historical" | "organic" | "mathematical" | "philosophical" | "economic" | "neutral";
export type TerrainStage = "undiscovered" | "explored" | "developing" | "mastered";
export type PlanetLook = {
  mastery: Mastery;
  stage: TerrainStage;
  review_suggested: boolean;
  family: PlanetFamily;
  /** 16 hex digits: everything drawn comes from this. */
  seed: string;
  generator_version: number;
};
/** A mapped concept that is not complete yet. Never counted as a planet. */
export type Silhouette = PlanetLook & {
  id: string;
  chapter: number;
  concept: number;
  chapter_title: string;
  title: string;
  why: string;
  difficulty: number;
};
export type LandmarkKind = "library" | "observatory" | "training" | "theater" | "broadcast" | "archive";
export type LessonSection = "comic" | "picture" | "audio" | "video" | "notes" | "teach_back" | "check";
/** Where in a lesson to open it. A place that is gone opens the lesson at the top. */
export type LessonSpot = { block: number } | { section: LessonSection };
export type LandmarkItem = {
  label: string;
  kind: string;
  /** Older or only related: listed, not counted. */
  aside: boolean;
  open:
    | { to: "lesson" }
    | { to: "block"; block: number }
    | { to: "section"; section: LessonSection }
    | { to: "page"; page: number; find: string | null }
    | { to: "review" }
    | { to: "notebook" };
};
export type Landmark = { landmark: LandmarkKind; populated: boolean; count: number; items: LandmarkItem[]; has_more: boolean };
export type PlanetRelation = "agrees" | "disagrees" | "builds_on" | "example_of" | "shared_idea" | "ai" | "keywords";
export type PlanetConnection = {
  id: string;
  book_id: string;
  book_title: string;
  chapter: number;
  concept: number;
  title: string;
  family: PlanetFamily;
  relation: PlanetRelation;
  /** This concept builds on, or is an example of, the other one. */
  outgoing: boolean;
  why: string;
  by: string;
};
export type PlanetDetail = PlanetLook & {
  id: string;
  book_id: string;
  book_title: string;
  chapter: number;
  concept: number;
  chapter_title: string;
  title: string;
  why: string;
  format: BookFormat;
  source_available: boolean;
  text_available: boolean;
  /** Complete in the lesson's sense, which is not mastery. */
  completed: boolean;
  read_first: boolean | null;
  evidence: ConceptEvidence;
  remapped: boolean;
  rich: boolean;
  inventory: Landmark[];
  connections: PlanetConnection[];
  connection_count: number;
};
/** One completed concept, drawn as a planet in its book's galaxy. */
export type Planet = PlanetLook & {
  id: string;
  chapter: number;
  concept: number;
  chapter_title: string;
  title: string;
  why: string;
  difficulty: number;
  quizzes: number;
  first_try: number;
  notes: number;
  questions: number;
  additions: number;
};
export type GalaxyBook = {
  id: string;
  title: string;
  creators: string[];
  pages: number;
  concepts: number;
  mapped: number;
  planets: Planet[];
  /** The mapped concepts that are not complete yet. */
  silhouettes: Silhouette[];
  /** One per mapped chapter: its star system. Completed concepts orbit it as planets. */
  systems?: { chapter: number; title: string; concepts: number }[];
  themes: string[];
};
export type PlanetLink = { from: string; to: string; why: string; kind: "ai" | "theme" };
export type Galaxy = { books: GalaxyBook[]; links: PlanetLink[]; bridges: { a: string; b: string; words: string[] }[] };

/** Page text that belongs to a concept; `quoted` when the lesson cites it word for word. */
export type Passage = { chapter: number; concept: number; title: string; text: string; quoted: boolean };
export type ConceptLink = { chapter: number; concept: number; title: string; start: number; end: number };
/** A book-page highlight, or with `lesson` ([chapter, concept]) a lesson annotation (page 0). */
export type Highlight = {
  id: string;
  page: number;
  text: string;
  note: string;
  lesson?: [number, number] | null;
  created_at: string;
};
export type ReviewQueue = { cards: ReviewCard[]; due: number; upcoming: number };
export type Lesson = {
  concept: string;
  hook: string;
  /** What the learner will be able to do, each backed by a passage. */
  objectives?: { text: string; evidence: Evidence[] }[];
  /** Titles of earlier concepts in the chapter this one builds on. */
  prerequisites?: string[];
  /** What carries the concept, strongest first; the layout follows it. */
  shape?: Shape[];
  /** The chapter passages the shape was read from. */
  basis?: { shape: Shape; evidence?: Evidence }[];
  blocks: Block[];
  /** Parts the learner hid (V05), with the place each came from. */
  hidden?: { at: number; block: Block }[];
};

/** V06: a lesson part translated by the model; its book passages stay in the book's language. */
export type Translation = { language: string; name: string; block: Block; at: string };

/** V05: what exporting one part would carry, and whether it may. */
export type ExportRights = { allowed: boolean; kind: string; passages: number; quoted_words: number; reason: string };

/** V04: a storyboard the model wrote and the app draws (crates/teaching/src/comic.rs). */
export type ComicLine = { speaker: string; text: string };
export type ComicCharacter = {
  name: string;
  role: string;
  look: { color: number; hair: "short" | "long" | "bun" | "none"; extra: "none" | "glasses" | "hat" | "scarf" };
};
export type ComicSetting = "room" | "office" | "field" | "camp" | "road" | "hall" | "market" | "night";
export type ComicPanel = { id: string; setting: ComicSetting; caption: string; lines: ComicLine[]; evidence: Evidence[] };
export type Comic = { title: string; cast: ComicCharacter[]; panels: ComicPanel[] };
export type ComicRecord = { comic: Comic; approved: boolean; change: string; at: string };
/** D03: what one picture shows, and who drew it at what cost. */
export interface Scene {
  scene: string;
  alt: string;
}
/** A paper as arXiv lists it; empty fields are ones arXiv leaves out. */
export interface ArxivPaper {
  id: string;
  version: number;
  title: string;
  authors: string[];
  summary: string;
  published: string;
  updated: string;
  category: string;
  comment: string | null;
  journal_ref: string | null;
  doi: string | null;
}
export interface PaperStatus {
  published: boolean;
  text: string;
}
export interface FoundPaper {
  paper: ArxivPaper;
  status: PaperStatus;
  book_id: string | null;
}
export interface PaperClaim {
  text: string;
  evidence: Evidence;
}
export interface PaperReport {
  question: PaperClaim[];
  hypotheses: PaperClaim[];
  methods: PaperClaim[];
  results: PaperClaim[];
  limitations: PaperClaim[];
  /** Claims left out because no passage backs them. */
  dropped: number;
  checked: boolean;
}
export interface PaperView {
  paper: ArxivPaper;
  status: PaperStatus;
  source_url: string;
  imported_at: string;
  report: PaperReport | null;
  /** Pages of a long paper the AI did not read. */
  skipped: number[];
  reported_at: string | null;
  references: { text: string; arxiv: string | null }[];
}
/** Services outside this computer, each off until turned on. Only "github", the check for new versions, starts on. */
/** One request that left this computer, without its words. */
export type SentRequest = { at: string; to: string; what: string; books: string[]; chars: number; titles: string[] };
export type PrivacyView = {
  /** Where AI requests go, or null while they stay on this computer. */
  cloud: string | null;
  profile_to_cloud: boolean;
  collections: { name: string; books: number; kept_here: boolean }[];
  sent: SentRequest[];
};
export type SpaceKind = "books" | "pictures" | "recordings" | "models" | "library" | "before_restore" | "version_before" | "covers" | "leftovers" | "other";

export type OutsideService = "arxiv" | "open_library" | "youtube" | "github";
/** A newer version of the app, and its page. */
export type Newer = { version: string; url: string; installs: boolean; notes: string[] };
/** The changes of the version that runs, once. `first`: no version was shown before. */
export type WhatsNew = { version: string; notes: string[]; first: boolean };
/** Which versions the learner hears of, and the version an update replaced. */
export type UpdateView = { channel: "finished" | "test"; before: string | null; brings_library: boolean; library_gone: boolean };
/** D05: a book or paper as a catalog lists it, and why it was suggested. */
export interface SuggestedSource {
  source: {
    id: string;
    catalog: Exclude<OutsideService, "github">;
    title: string;
    by: string;
    year: number | null;
    facts: string[];
    url: string;
    cover: string | null;
  };
  relevance: string | null;
  view: string | null;
}
export type AcceptedSource = SuggestedSource & { record_id: string; topic: string; accepted_at: string };
/** D02: a part of a YouTube video, in seconds. */
export interface VideoSegment {
  video: string;
  title: string;
  channel: string;
  published: string | null;
  chapter: string | null;
  start: number;
  end: number | null;
  relevance: string | null;
}
export interface AttachedVideo {
  record_id: string;
  segment: VideoSegment;
  note: string;
  unavailable: string | null;
  at: string;
}

export interface Illustration {
  id: string;
  scene: Scene;
  engine: MangaEngine;
  model: string;
  quality: string;
  cost_microusd: number | null;
  digest: string;
  at: string;
}
export interface IllustrationQuote {
  engine: MangaEngine;
  model: string;
  quality: string;
  prompt: string;
  estimate_usd: number | null;
  left_usd: number | null;
  blocked: string | null;
  saved: boolean;
}

/** One drawn manga page (ADR 0008): which storyboard panels it holds and its newest drawing. */
export type NarrationMode = "exact" | "conversation" | "discussion";
/** One spoken segment and its saved audio file. `part` is the lesson block it belongs to. */
export type Clip = {
  part: number | null;
  /** The step, event or box of that part. */
  item?: number;
  speaker: string;
  text: string;
  evidence?: Evidence;
  digest: string;
  ms: number;
};
export type Narration = {
  id: string;
  book_id: string;
  book_title: string;
  chapter: number;
  concept: number;
  read_first: boolean;
  title: string;
  mode: NarrationMode;
  /** A chapter's own text, not a lesson. */
  book: boolean;
  clips: Clip[];
  at: string;
  /** The lesson changed after this was recorded. */
  stale: boolean;
  /** Where the learner stopped: clip and seconds into it. */
  clip: number;
  seconds: number;
};
export type AudioLibrary = { items: Narration[]; bytes: number; limit_mb: number };

export type ComicPage = { page: number; panels: string[]; digest: string | null; current: boolean };
export type MangaEngine = "openai" | "codex";
/** One drawn page in the comic library; `earlier` holds older drawings, newest first. */
export type ShelfPage = { chapter: number; concept: number; page: number; title: string; digest: string; earlier: string[] };
export type MangaVolume = { number: number; first_chapter: number; last_chapter: number; pages: ShelfPage[] };
export type BookManga = { book_id: string; volumes: MangaVolume[] };
export type MangaSettings = {
  engine: MangaEngine;
  has_key: boolean;
  model: string;
  quality: string;
  budget_usd: number;
  spent_usd: number;
};

export type Shape = "argument" | "quantity" | "process" | "trade_off" | "spectrum" | "story";

export type Answer = {
  answered: boolean;
  paragraphs: string[];
  quotes: { text: string; page: number | null; verified: boolean }[];
};
export type QaRecord = {
  id: string;
  /** The question this follows up on. */
  parent?: string | null;
  /** The lesson passage it is about. */
  anchor?: string | null;
  chapter: number;
  concept: number | null;
  question: string;
  answer: Answer;
  asked_at: string;
};

/** The learner profile (Settings > You). Empty strings mean no preference. */
export type Profile = {
  onboarded: boolean;
  goals: string;
  level: string;
  depth: string;
  minutes: number | null;
  interests: string[];
  formats: string[];
  style: string;
  teacher: string;
  subjects: Record<string, { goals: string; level: string; depth: string }>;
  observe: boolean;
  observed: { simpler: number; deeper: number; questions: number; corrections: number; confusions: string[] };
  /** Opt-in: a system notification when review questions are due. */
  remind: boolean;
  compare: boolean;
};

export type Progress = {
  /** Where the learner was: chapter, concept and the part of the lesson. */
  last: { chapter: number; concept: number | null; block?: number | null } | null;
  /** Concepts read to the end, as "chapter/concept". */
  done: string[];
  /** Concepts complete: every quiz answered, 80%+ right on the first try. */
  passed: string[];
  /** Quiz picks in order, keyed "chapter/concept/question". */
  quiz: Record<string, number[]>;
};

export type Settings = {
  base_url: string;
  model: string;
  input_price: number;
  output_price: number;
  /** null until a limit was saved; a saved 0 means the provider is off. */
  budget_usd: number | null;
  spent_usd: number;
  /** Sent back with a save, which is refused if the settings changed since. */
  revision: number;
  /** Installed local AI model in use (catalog id), or null for the cloud provider. */
  local_model: string | null;
};
export type SettingsInput = Omit<Settings, "spent_usd"> & { api_key: string; use_old_key: boolean };
/** `old`: an earlier version saved a key without saying which address it is for. */
export type ProviderKey = { saved: boolean; old: boolean };

/** A downloadable local model (catalog in crates/desktop/src/models.rs). */
export type VoiceModel = {
  id: string;
  /** Speech to text, text to speech, or an AI model for lessons. */
  kind: "stt" | "tts" | "llm" | "embed";
  name: string;
  by: string;
  languages: string;
  license: string;
  blurb: string;
  /** 1 to 5. */
  quality: number;
  speed: number;
  /** Bytes to download. */
  download: number;
  /** Memory it needs to run comfortably, in GB (AI models only). */
  ram_gb: number;
  installed: boolean;
  /** Bytes used once installed. */
  on_disk: number;
};
export type ModelProgress = { id: string; done: number; total: number; stage: "engine" | "download" | "unpack" };

export type Backups = {
  folder: string | null;
  /** The folder can be reached now. */
  there: boolean;
  last: number | null;
  problem: string | null;
  damaged: { what: string; place: string; saved: boolean }[];
  backups: { path: string; name: string; made_at: string | null; books: number }[];
  kept: KeptLibrary[];
};
/** `plain`: its files are still unencrypted, from an older version. */
export type KeptLibrary = { name: string; at: number; bytes: number; plain: boolean };
/** What an older version left unencrypted. `left` counts the damaged ones too. */
export type OlderFiles = { ask: boolean; left: number; unused: number; unread: boolean; running: boolean; problem: string | null; damaged: string[] };
export type CheckedBackup = { stage: string; made_at: string; books: string[]; lost: string[] };
/** Something a library copy does not hold, and the reason. */
export type LeftOut = { what: string; why: string };
export type SavedCopy = { path: string; bytes: number; books: number; left_out: LeftOut[] };
export type ComingCopy = {
  path: string;
  created_at: string;
  sharing: boolean;
  books: { title: string; here: boolean }[];
  lessons: number;
  recordings: number;
  drawings: number;
  left_out: LeftOut[];
};

export const api = {
  voiceModels: () => invoke<VoiceModel[]>("voice_models"),
  downloadModel: (id: string) => invoke<void>("download_model", { id }),
  cancelModelDownload: (id: string) => invoke<void>("cancel_model_download", { id }),
  deleteModel: (id: string) => invoke<void>("delete_model", { id }),
  testModelSpeed: (id: string) => invoke<string>("test_model_speed", { id }),
  modelsFolder: () => invoke<string>("models_folder"),
  memoryGb: () => invoke<number>("memory_gb"),
  /** A WAV file of `text` read by installed voice model `id`. */
  speak: (id: string, text: string, speed: number, speaker?: number) => invoke<string>("speak", { id, text, speed, speaker }),
  /** Text from 16 kHz mono samples, by installed speech model `id`. */
  transcribe: (id: string, samples: number[]) => invoke<string>("transcribe", { id, samples }),
  books: () => invoke<BookCard[]>("books"),
  saveCopy: (books: string[], sharing: boolean) =>
    // en-CA writes the date as 2026-12-18.
    invoke<SavedCopy | null>("save_library_copy", { books, sharing, day: new Date().toLocaleDateString("en-CA") }),
  backups: () => invoke<Backups>("backups_view"),
  chooseBackupFolder: () => invoke<Backups | null>("choose_backup_folder"),
  backUpNow: () => invoke<Backups>("back_up_now"),
  stopBackups: () => invoke<Backups>("stop_backups"),
  repairFiles: () => invoke<Backups>("repair_files"),
  checkBackup: (path?: string) => invoke<CheckedBackup | null>("check_backup", { path: path ?? null }),
  forgetCheckedBackup: (stage: string) => invoke<void>("forget_checked_backup", { stage }),
  restoreLibrary: (name: string) => invoke<void>("restore_library", { name }),
  deleteKeptLibrary: (name: string) => invoke<Backups>("delete_kept_library", { name }),
  openCopy: () => invoke<ComingCopy | null>("open_library_copy"),
  bringInCopy: () => invoke<{ books: number; here: string[] }>("bring_in_library_copy"),
  pickBook: () => invoke<boolean>("pick_book"),
  importBook: () => invoke<BookCard>("import_book_file").then((b) => (b.duplicate ? b : noted("book", b))),
  organization: (bookId: string) => invoke<Organization>("organization", { bookId }),
  organize: (bookId: string, collections: string[], tags: string[]) =>
    invoke<void>("organize", { bookId, collections, tags }),
  suggestLabels: (bookId: string) =>
    invoke<{ collections: string[]; tags: string[] }>("suggest_labels", { bookId }),
  removalPreview: (bookId: string) => invoke<RemovalPreview>("removal_preview", { bookId }),
  removeBook: (bookId: string, keep: boolean) => invoke<void>("remove_book", { bookId, keep }),
  graphView: (collection: string | null) => invoke<GraphView>("graph_view", { collection }),
  /** True when a book removed meanwhile was left out. */
  compareBooks: (collection: string | null) =>
    invoke<boolean>("compare_books", { collection }).then((r) => announce("comparison-saved", r)),
  graphEdit: (edit: GraphEdit) => invoke<void>("graph_edit", { edit }),
  search: (query: string, bookId: string | null, collection: string | null) =>
    invoke<SearchResults>("search", { query, bookId, collection }),
  answerSearch: (query: string, bookId: string | null, collection: string | null) =>
    invoke<SearchAnswer>("answer_search", { query, bookId, collection }),
  outline: (bookId: string) => invoke<Outline>("outline", { bookId }),
  chapterSource: (bookId: string, chapter: number) =>
    invoke<SourcePage[]>("chapter_source", { bookId, chapter }),
  chapterPlan: (bookId: string, chapter: number, regenerate = false) =>
    invoke<ChapterPlan>("chapter_plan", { bookId, chapter, regenerate }),
  lesson: (bookId: string, chapter: number, concept: number, regenerate = false, readFirst = false, depth: string | null = null) =>
    invoke<Lesson>("lesson", { bookId, chapter, concept, regenerate, readFirst, depth }),
  diagnose: (bookId: string, chapter: number, concept: number, question: string, picked: number, readFirst = false) =>
    invoke<{ misunderstanding: string; lesson: Lesson }>("diagnose", { bookId, chapter, concept, question, picked, readFirst }),
  questions: (bookId: string, chapter: number, concept: number | null) =>
    invoke<QaRecord[]>("questions", { bookId, chapter, concept }),
  ask: (bookId: string, chapter: number, concept: number | null, question: string, parent: string | null = null, anchor: string | null = null) =>
    invoke<QaRecord>("ask", { bookId, chapter, concept, question, parent, anchor }).then((q) => noted("question", q)),
  testerPath: () => invoke<TesterPath>("tester_path"),
  note: (event: TesterEvent) => void noted(event, null),
  testerStats: () => invoke<TesterStats>("tester_stats"),
  testerVisual: (into: boolean, seconds: number) => invoke<void>("tester_visual", { into, seconds }),
  study: () => invoke<StudyView>("study_view", { day: today() }),
  studyStart: (tester: number) => invoke<StudyView>("study_start", { tester, day: today() }),
  studyAnswer: (index: number, answers: StudyAnswer[]) => invoke<void>("study_answer", { index, answers, day: today() }),
  studyDone: (index: number) => invoke<void>("study_done", { index, day: today() }),
  studyMinute: (index: number) => invoke<void>("study_minute", { index, day: today() }),
  studyText: (index: number) => invoke<string>("study_text", { index, day: today() }),
  studyPreference: (text: string) => invoke<void>("study_preference", { text }),
  problemReport: (told: string) => invoke<string>("problem_report", { failures, told, day: today() }),
  /** Where it was saved; null when the learner cancelled. */
  saveProblemReport: (text: string) =>
    invoke<string | null>("save_problem_report", { text, day: new Date().toLocaleDateString("en-CA") }),
  /** Lessons in progress, most recent first (at most 3). */
  continueLearning: () =>
    invoke<{ book_id: string; title: string; format: BookFormat; chapter: number; chapter_title: string; concept: number; concept_title: string; done: number; total: number; at: string }[]>("continue_learning"),
  getProfile: () => invoke<Profile>("get_profile"),
  saveProfile: (profile: Profile) => invoke<Profile>("save_profile", { profile }),
  deleteProfile: () => invoke<Profile>("delete_profile"),
  privacy: () => invoke<PrivacyView>("privacy"),
  shareProfile: (allowed: boolean) => invoke<PrivacyView>("share_profile", { allowed }),
  keepHere: (collection: string, keep: boolean) => invoke<PrivacyView>("keep_here", { collection, keep }),
  /** Titles of the books that comparisons and paths leave out now. */
  keptBack: () => invoke<string[]>("kept_back"),
  clearSent: () => invoke<PrivacyView>("clear_sent"),
  deleteLearningHistory: () => invoke<void>("delete_learning_history"),
  olderFiles: () => invoke<OlderFiles>("older_files"),
  encryptOlderFiles: () => invoke<OlderFiles>("encrypt_older_files"),
  encryptLater: () => invoke<void>("encrypt_later"),
  spaceUsed: () => invoke<{ kind: SpaceKind; bytes: number }[]>("space_used"),
  clearRemade: () => invoke<number>("clear_remade"),
  assetUsage: () => invoke<{ used: number; limit: number }>("asset_usage"),
  setAssetQuota: (limit: number) => invoke<{ used: number; limit: number }>("set_asset_quota", { limit }),
  editLessonBlock: (bookId: string, chapter: number, concept: number, index: number, op: "up" | "down" | "remove", readFirst = false) =>
    invoke<Lesson>("edit_lesson_block", { bookId, chapter, concept, index, op, readFirst }),
  hideLessonPart: (bookId: string, chapter: number, concept: number, index: number, readFirst = false) =>
    invoke<Lesson>("hide_lesson_part", { bookId, chapter, concept, index, readFirst }),
  showLessonPart: (bookId: string, chapter: number, concept: number, hidden: number, readFirst = false) =>
    invoke<Lesson>("show_lesson_part", { bookId, chapter, concept, hidden, readFirst }),
  regenerateLessonPart: (bookId: string, chapter: number, concept: number, index: number, readFirst = false) =>
    invoke<Lesson>("regenerate_lesson_part", { bookId, chapter, concept, index, readFirst }),
  partTranslation: (bookId: string, chapter: number, concept: number, index: number, language: string, readFirst = false) =>
    invoke<Translation | null>("part_translation", { bookId, chapter, concept, index, language, readFirst }),
  translatePart: (bookId: string, chapter: number, concept: number, index: number, language: string, readFirst = false) =>
    invoke<Translation>("translate_part", { bookId, chapter, concept, index, language, readFirst }),
  partExportPreview: (bookId: string, chapter: number, concept: number, index: number, readFirst = false) =>
    invoke<ExportRights>("part_export_preview", { bookId, chapter, concept, index, readFirst }),
  /** Opens the save dialog in the app; resolves to the saved path, or null when cancelled. */
  exportLessonPart: (bookId: string, chapter: number, concept: number, index: number, readFirst: boolean, html: string) =>
    invoke<string | null>("export_lesson_part", { bookId, chapter, concept, index, readFirst, html }),
  readPages: (bookId: string, start: number, end: number) =>
    invoke<SourcePage[]>("read_pages", { bookId, start, end }),
  conceptPages: (bookId: string, chapter: number, concept: number) =>
    invoke<{ start: number; end: number }>("concept_pages", { bookId, chapter, concept }),
  /** The printed page as a PNG (PDF only). */
  pageImage: (bookId: string, page: number) => invoke<string>("page_image", { bookId, page }),
  rewriteBlock: (bookId: string, chapter: number, concept: number, index: number, deeper: boolean, readFirst = false) =>
    invoke<Lesson>("rewrite_block", { bookId, chapter, concept, index, deeper, readFirst }),
  amendLesson: (bookId: string, chapter: number, concept: number, question: string, phrase: string | null, after: number, readFirst = false) =>
    invoke<Lesson>("amend_lesson", { bookId, chapter, concept, question, phrase, after, readFirst }),
  correctClaim: (bookId: string, chapter: number, concept: number, index: number, text: string, readFirst = false) =>
    invoke<Lesson>("correct_claim", { bookId, chapter, concept, index, text, readFirst }),
  lessonHistory: (bookId: string, chapter: number, concept: number, readFirst = false) =>
    invoke<{ change: string; at: string; blocks: number }[]>("lesson_history", { bookId, chapter, concept, readFirst }),
  restoreLesson: (bookId: string, chapter: number, concept: number, version: number, readFirst = false) =>
    invoke<Lesson>("restore_lesson", { bookId, chapter, concept, version, readFirst }),
  comic: (bookId: string, chapter: number, concept: number) => invoke<ComicRecord | null>("comic", { bookId, chapter, concept }),
  planComic: (bookId: string, chapter: number, concept: number) => invoke<ComicRecord>("plan_comic", { bookId, chapter, concept }),
  approveComic: (bookId: string, chapter: number, concept: number, reviewed: string) =>
    invoke<ComicRecord>("approve_comic", { bookId, chapter, concept, reviewed }),
  editComicPanel: (bookId: string, chapter: number, concept: number, panel: string, caption: string, lines: ComicLine[]) =>
    invoke<ComicRecord>("edit_comic_panel", { bookId, chapter, concept, panel, caption, lines }),
  comicHistory: (bookId: string, chapter: number, concept: number) =>
    invoke<{ change: string; at: string; approved: boolean }[]>("comic_history", { bookId, chapter, concept }),
  comicPages: (bookId: string, chapter: number, concept: number) =>
    invoke<ComicPage[]>("comic_pages", { bookId, chapter, concept }),
  drawComicPage: (bookId: string, chapter: number, concept: number, page: number) =>
    invoke<void>("draw_comic_page", { bookId, chapter, concept, page }),
  comicImage: (digest: string) => invoke<string>("comic_image", { digest }),
  narrations: (bookId: string, chapter: number, concept: number, readFirst = false) =>
    invoke<Narration[]>("narrations", { bookId, chapter, concept, readFirst }),
  narrate: (bookId: string, chapter: number, concept: number, readFirst: boolean, mode: NarrationMode, engine: string, voice: string) =>
    invoke<Narration>("narrate", { bookId, chapter, concept, readFirst, mode, engine, voice }),
  narrateChapter: (bookId: string, chapter: number, engine: string, voice: string) =>
    invoke<Narration>("narrate_chapter", { bookId, chapter, engine, voice }),
  exportAudiobook: (bookId: string) => invoke<string | null>("export_audiobook", { bookId }),
  narrationAudio: (digest: string) => invoke<string>("narration_audio", { digest }),
  audioLibrary: () => invoke<AudioLibrary>("audio_library"),
  saveAudioLimit: (limitMb: number) => invoke<void>("save_audio_limit", { limitMb }),
  deleteNarration: (id: string) => invoke<void>("delete_narration", { id }),
  saveNarrationPosition: (id: string | null, clip: number, seconds: number) =>
    invoke<void>("save_narration_position", { id, clip, seconds }),
  lastNarration: () => invoke<Narration | null>("last_narration"),
  mangaLibrary: (bookId?: string) => invoke<BookManga[]>("manga_library", { bookId: bookId ?? null }),
  illustrations: (bookId: string, chapter: number, concept: number) =>
    invoke<Illustration[]>("illustrations", { bookId, chapter, concept }),
  planIllustration: (bookId: string, chapter: number, concept: number, readFirst: boolean) =>
    invoke<Scene>("plan_illustration", { bookId, chapter, concept, readFirst }),
  illustrationQuote: (bookId: string, chapter: number, concept: number, scene: string, color: string) =>
    invoke<IllustrationQuote>("illustration_quote", { bookId, chapter, concept, scene, color }),
  /** `agreed` is the quote the learner read: a changed setting refuses the draw. */
  drawIllustration: (bookId: string, chapter: number, concept: number, scene: Scene, color: string, agreed: IllustrationQuote) =>
    invoke<Illustration>("draw_illustration", { bookId, chapter, concept, scene, color, agreed }),
  outsideAccess: () => invoke<OutsideService[]>("outside_access"),
  allowOutside: (service: OutsideService, allowed: boolean) =>
    invoke<OutsideService[]>("allow_outside", { service, allowed }),
  newerVersion: () => invoke<Newer | null>("newer_version"),
  installUpdate: (version: string) => invoke<void>("install_update", { version }),
  undoUpdate: () => invoke<void>("undo_update"),
  updateView: () => invoke<UpdateView>("update_view"),
  whatsNew: () => invoke<WhatsNew | null>("whats_new"),
  releaseNotes: () => invoke<WhatsNew>("release_notes"),
  setUpdateChannel: (channel: UpdateView["channel"]) => invoke<UpdateView>("set_update_channel", { channel }),
  openPage: (url: string) => invoke<void>("open_page", { url }),
  outsidePicture: (service: OutsideService, id: string) => invoke<string>("outside_picture", { service, id }),
  findSources: (topic: string, why: string, words: string) =>
    invoke<{ sources: SuggestedSource[]; problems: string[] }>("find_sources", { topic, why, words }),
  acceptSource: (topic: string, suggested: SuggestedSource) => invoke<void>("accept_source", { topic, suggested }),
  acceptedSources: () => invoke<AcceptedSource[]>("accepted_sources"),
  removeSource: (recordId: string) => invoke<void>("remove_source", { recordId }),
  hasVideoKey: () => invoke<boolean>("has_video_key"),
  saveVideoKey: (key: string) => invoke<void>("save_video_key", { key }),
  forgetVideoKey: () => invoke<void>("forget_video_key"),
  findVideos: (bookId: string, chapter: number, concept: number, words: string) =>
    invoke<VideoSegment[]>("find_videos", { bookId, chapter, concept, words }),
  videoFromLink: (link: string) => invoke<VideoSegment>("video_from_link", { link }),
  answerVideo: (bookId: string, chapter: number, concept: number, segment: VideoSegment, accept: boolean) =>
    invoke<void>("answer_video", { bookId, chapter, concept, segment, accept }),
  videos: (bookId: string, chapter: number, concept: number) =>
    invoke<AttachedVideo[]>("videos", { bookId, chapter, concept }),
  noteVideo: (recordId: string, note: string) => invoke<void>("note_video", { recordId, note }),
  removeVideo: (recordId: string) => invoke<void>("remove_video", { recordId }),
  /** Where the player for a part of a video lives, on this computer. */
  videoPlayer: (video: string, start: number, end: number | null) => invoke<string>("video_player", { video, start, end }),
  checkVideo: (recordId: string, video: string) => invoke<string | null>("check_video", { recordId, video }),
  findPapers: (words: string) => invoke<FoundPaper[]>("find_papers", { words }),
  importPaper: (id: string) => invoke<string>("import_paper", { id }),
  paper: (bookId: string) => invoke<PaperView | null>("paper", { bookId }),
  readPaper: (bookId: string) => invoke<void>("read_paper", { bookId }),
  deleteIllustration: (id: string) => invoke<void>("delete_illustration", { id }),
  mangaSettings: () => invoke<MangaSettings>("manga_settings"),
  saveMangaSettings: (input: { engine: MangaEngine; api_key: string; model: string; quality: string; budget_usd: number }) =>
    invoke<void>("save_manga_settings", { input }),
  codexStatus: () => invoke<{ installed: boolean; signed_in: boolean }>("codex_status"),
  restoreComic: (bookId: string, chapter: number, concept: number, version: number) =>
    invoke<ComicRecord>("restore_comic", { bookId, chapter, concept, version }),
  chapterCoverage: (bookId: string, chapter: number) =>
    invoke<{ pages: number[]; cited: number[] }>("chapter_coverage", { bookId, chapter }),
  expandPhrase: (bookId: string, chapter: number, concept: number, phrase: string, after: number, readFirst = false) =>
    invoke<Lesson>("expand_phrase", { bookId, chapter, concept, phrase, after, readFirst }),
  bookMap: (bookId: string, build: boolean) => invoke<BookMap>("book_map", { bookId, build }),
  lessonForms: (bookId: string, chapter: number) =>
    invoke<(boolean | null)[]>("lesson_forms", { bookId, chapter }),
  chapterLessons: (bookId: string, chapter: number) =>
    invoke<(Lesson | null)[]>("chapter_lessons", { bookId, chapter }),
  pageConcepts: (bookId: string) => invoke<ConceptLink[]>("page_concepts", { bookId }),
  galaxy: () => invoke<Galaxy>("galaxy"),
  planetDetail: (bookId: string, chapter: number, concept: number) => invoke<PlanetDetail>("planet_detail", { bookId, chapter, concept }),
  bookCover: (bookId: string) => invoke<string>("book_cover", { bookId }),
  pagePassages: (bookId: string, page: number) => invoke<Passage[]>("page_passages", { bookId, page }),
  notebook: () => invoke<Note[]>("notebook"),
  saveNote: (note: Note) => invoke<Note>("save_note", { note }),
  deleteNote: (id: string) => invoke<void>("delete_note", { id }),
  exportNote: (note: Note) => invoke<string | null>("export_note", { note }),
  exportLesson: (bookId: string, lesson: Lesson) => invoke<string | null>("export_lesson", { bookId, lesson }),
  allHighlights: () => invoke<Marked[]>("all_highlights"),
  highlights: (bookId: string) => invoke<Highlight[]>("highlights", { bookId }),
  addHighlight: (bookId: string, page: number, text: string) =>
    invoke<Highlight>("add_highlight", { bookId, page, text }),
  annotateLesson: (bookId: string, chapter: number, concept: number, text: string, note = "") =>
    invoke<Highlight>("add_highlight", { bookId, page: 0, text, lesson: [chapter, concept], note }),
  setHighlightNote: (bookId: string, id: string, note: string, expected?: string) =>
    invoke<Highlight[]>("edit_highlight", { bookId, id, note, expected }),
  deleteHighlight: (bookId: string, id: string, expected?: string) =>
    invoke<Highlight[]>("edit_highlight", { bookId, id, delete: true, expected }),
  explanations: (bookId: string, chapter: number, concept: number) =>
    invoke<ExplainRecord[]>("explanations", { bookId, chapter, concept }),
  conceptMastery: (bookId: string, chapter: number, concept: number) =>
    invoke<MasteryView>("concept_mastery", { bookId, chapter, concept }),
  startAssessment: (bookId: string, chapter: number, concept: number) =>
    invoke<RubricQuestion[]>("start_assessment", { bookId, chapter, concept }),
  gradeAssessment: (bookId: string, chapter: number, concept: number, questions: RubricQuestion[], answers: string[]) =>
    invoke<Graded>("grade_assessment", { bookId, chapter, concept, questions, answers }),
  learningPaths: () => invoke<LearningPath[]>("learning_paths"),
  knowledgeProfile: () => invoke<KnowledgeView>("knowledge_profile"),
  lessonEvaluation: () => invoke<EvaluationView>("lesson_evaluation"),
  /** All paths, the new one first, and whether a book removed meanwhile was left out. */
  createPath: (objective: string) =>
    invoke<[LearningPath[], boolean]>("create_path", { objective }).then((r) => announce("paths-saved", r)),
  editPath: (id: string, edit: PathEdit) => invoke<LearningPath[]>("edit_path", { id, edit }),
  explainBack: (bookId: string, chapter: number, concept: number, explanation: string) =>
    invoke<ExplainRecord>("explain_back", { bookId, chapter, concept, explanation }),
  reviewMissed: (bookId: string, chapter: number, concept: number, question: string) =>
    invoke<void>("review_missed", { bookId, chapter, concept, question }),
  scenarioPath: (bookId: string, chapter: number, concept: number, situation: string, path: string[], best: boolean) =>
    invoke<void>("scenario_path", { bookId, chapter, concept, situation, path, best }),
  reviewDue: () => invoke<ReviewQueue>("review_due"),
  reviewAnswer: (bookId: string, chapter: number, concept: number, question: string, correct: boolean) =>
    invoke<void>("review_answer", { bookId, chapter, concept, question, correct }),
  getProgress: (bookId: string) => invoke<Progress>("get_progress", { bookId }),
  saveProgress: (bookId: string, progress: Progress) =>
    invoke<void>("save_progress", { bookId, progress }),
  getSettings: () => invoke<Settings>("get_settings"),
  providerKey: (baseUrl: string) => invoke<ProviderKey>("provider_key", { baseUrl }),
  forgetProviderKey: (baseUrl: string | null) => invoke<void>("forget_provider_key", { baseUrl }),
  saveSettings: (input: SettingsInput) => invoke<void>("save_settings", { input }),
};

/** Stable per-book hue so every book gets its own visual world (VD01). */
/** A version's change note, with a restored version's timestamp shown in the reader's time zone. */
export function changeLabel(change: string): string {
  const m = /^Restored the version from (\d{4}-\d\d-\d\dT\S+)$/.exec(change);
  const at = m ? new Date(m[1]) : null;
  return at && !isNaN(at.getTime()) ? `Restored the version from ${at.toLocaleString()}` : change;
}

export function bookHue(title: string): number {
  let h = 0;
  for (const ch of title) h = (h * 31 + ch.codePointAt(0)!) % 360;
  return h;
}

/**
 * Load a book's progress and save every change. Changes made before the
 * saved progress has loaded wait and are applied on top of it, so an early
 * write can never replace stored progress with an empty record.
 */
export function useProgress(bookId: string): [Progress | null, (change: (p: Progress) => Progress) => void] {
  const [progress, setProgress] = useState<Progress | null>(null);
  const latest = useRef<Progress | null>(null);
  const pending = useRef<((p: Progress) => Progress)[]>([]);
  const writable = useRef(false);
  const [looks, setLooks] = useState(0);
  // Deleted quiz answers must not come back with the next save from this page.
  useEffect(() => {
    const again = () => {
      latest.current = null;
      pending.current = [];
      setLooks((n) => n + 1);
    };
    window.addEventListener("history-deleted", again);
    return () => window.removeEventListener("history-deleted", again);
  }, []);

  useEffect(() => {
    let live = true;
    latest.current = null;
    const apply = (loaded: Progress, save: boolean) => {
      if (!live) return;
      const merged = pending.current.reduce((p, change) => change(p), loaded);
      const changed = pending.current.length > 0;
      pending.current = [];
      latest.current = merged;
      writable.current = save;
      setProgress(merged);
      if (save && changed) api.saveProgress(bookId, merged).catch(() => {});
    };
    api.getProgress(bookId).then(
      (p) => apply(p, true),
      // Unreadable progress: show an empty record but never overwrite it.
      () => apply({ last: null, done: [], passed: [], quiz: {} }, false),
    );
    return () => {
      live = false;
    };
  }, [bookId, looks]);

  const update = useCallback(
    (change: (p: Progress) => Progress) => {
      if (!latest.current) {
        pending.current.push(change);
        return;
      }
      const next = change(latest.current);
      if (next === latest.current) return;
      latest.current = next;
      setProgress(next);
      if (writable.current) api.saveProgress(bookId, next).catch(() => {});
    },
    [bookId],
  );
  return [progress, update];
}

/** Share of a lesson's quizzes that must be right on the first try. */
export const PASS_SHARE = 0.8;

export type QuizStatus = { total: number; answered: number; firstTry: number; passed: boolean };

/** Score a lesson's quizzes from the saved picks ("chapter/concept/question"). */
export function quizStatus(blocks: Block[], picks: Record<string, number[]>, key: string): QuizStatus {
  const quizzes = blocks.filter((b): b is Extract<Block, { type: "quiz" }> => b.type === "quiz");
  let answered = 0;
  let firstTry = 0;
  for (const q of quizzes) {
    const tries = picks[`${key}/${q.question}`] ?? [];
    if (tries.includes(q.answer)) answered++;
    if (tries[0] === q.answer) firstTry++;
  }
  const total = quizzes.length;
  return { total, answered, firstTry, passed: total === 0 || (answered === total && firstTry / total >= PASS_SHARE) };
}

/** "page" for PDFs, "section" for EPUBs (split into page-sized sections). */
export const pageWord = (format: BookFormat | undefined, plural = false) =>
  (format === "epub" ? "section" : "page") + (plural ? "s" : "");

export function errorText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e);
}
