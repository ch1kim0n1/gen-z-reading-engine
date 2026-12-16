// Typed wrappers over the Rust commands in crates/desktop/src/main.rs.
import { invoke } from "@tauri-apps/api/core";

export type BookCard = { id: string; title: string; creators: string[]; pages: number };
export type ChapterView = {
  index: number;
  title: string;
  start_page: number;
  end_page: number;
  mapped: boolean;
  teachable: boolean;
};
export type Outline = { id: string; title: string; creators: string[]; chapters: ChapterView[] };
export type SourcePage = { page: number; text: string };
export type Concept = { title: string; why: string; difficulty: number };
export type ChapterPlan = { summary: string; concepts: Concept[] };

export type DiagramNode = { id: string; label: string; detail: string };
export type DiagramEdge = { from: string; to: string; label: string };
export type Block =
  | { type: "explain"; title: string; paragraphs: string[] }
  | { type: "key_idea"; text: string }
  | { type: "analogy"; text: string }
  | { type: "diagram"; title: string; nodes: DiagramNode[]; edges: DiagramEdge[] }
  | { type: "steps"; title: string; steps: { title: string; detail: string }[] }
  | { type: "compare"; title: string; columns: string[]; rows: { label: string; cells: string[] }[] }
  | { type: "timeline"; title: string; events: { when: string; what: string }[] }
  | { type: "quote"; text: string; page: number | null; verified: boolean }
  | { type: "quiz"; question: string; options: string[]; answer: number; explanation: string }
  | { type: "flashcards"; cards: { front: string; back: string }[] }
  | { type: "scenario"; situation: string; choices: { label: string; outcome: string; best: boolean }[] };
export type Lesson = { concept: string; hook: string; blocks: Block[] };

export type Settings = {
  base_url: string;
  model: string;
  input_price: number;
  output_price: number;
  budget_usd: number;
  spent_usd: number;
  has_key: boolean;
};
export type SettingsInput = Omit<Settings, "spent_usd" | "has_key"> & { api_key: string };

export const api = {
  books: () => invoke<BookCard[]>("books"),
  importPdf: (path: string) => invoke<BookCard>("import_pdf", { path }),
  outline: (bookId: string) => invoke<Outline>("outline", { bookId }),
  chapterSource: (bookId: string, chapter: number) =>
    invoke<SourcePage[]>("chapter_source", { bookId, chapter }),
  chapterPlan: (bookId: string, chapter: number, regenerate = false) =>
    invoke<ChapterPlan>("chapter_plan", { bookId, chapter, regenerate }),
  lesson: (bookId: string, chapter: number, concept: number, regenerate = false) =>
    invoke<Lesson>("lesson", { bookId, chapter, concept, regenerate }),
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (input: SettingsInput) => invoke<void>("save_settings", { input }),
};

/** Stable per-book hue so every book gets its own visual world (VD01). */
export function bookHue(title: string): number {
  let h = 0;
  for (const ch of title) h = (h * 31 + ch.codePointAt(0)!) % 360;
  return h;
}

export function errorText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e);
}
