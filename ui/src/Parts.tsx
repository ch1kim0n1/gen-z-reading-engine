import { Download, Eye, Loader2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { api, type Block, type ExportRights, type Lesson } from "./api";

/*
 * V05: the parts of a lesson the learner hid, and exporting one part as a
 * web page. The export is the part as the app drew it, with the app's own
 * styles and the book's colors, and no scripts.
 */

const KIND: Record<string, string> = {
  explain: "Explanation",
  key_idea: "Key idea",
  analogy: "Analogy",
  diagram: "Diagram",
  balance: "Balance",
  dial: "Dial",
  scene: "Scene",
  plot: "Plot",
  equation: "Equation",
  steps: "Steps",
  compare: "Comparison",
  timeline: "Timeline",
  quote: "Quote",
  quiz: "Quiz",
  flashcards: "Flashcards",
  scenario: "Scenario",
  counterpoint: "Counterpoint",
};

export const partKind = (type: string) => KIND[type] ?? "Part";

/** A short line that says which part this is. */
function partLine(block: Block): string {
  const b = block as Record<string, unknown>;
  const text = ["title", "text", "question", "situation", "prompt"].map((k) => b[k]).find((v) => typeof v === "string");
  const line = typeof text === "string" ? text : "";
  return line.length > 90 ? `${line.slice(0, 90)}…` : line;
}

export function HiddenParts({ lesson, onShow }: { lesson: Lesson; onShow: (hidden: number) => void }) {
  if (!lesson.hidden?.length) return null;
  return (
    <section className="block hidden-parts" aria-labelledby="hidden-parts-title">
      <h2 className="kicker" id="hidden-parts-title">
        Hidden parts ({lesson.hidden.length})
      </h2>
      <ul>
        {lesson.hidden.map((h, i) => (
          <li key={i}>
            <span className="badge">{partKind(h.block.type)}</span>
            <span className="muted">{partLine(h.block)}</span>
            <button className="btn ghost" aria-label={`Show again: ${partKind(h.block.type)}, ${partLine(h.block)}`} onClick={() => onShow(i)}>
              <Eye size={12} /> Show again
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}

const escape = (s: string) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]!);

/** Parts that show one item at a time get every item written out, since the
 * exported page has no buttons to step through them. */
function allItems(block: Block): string {
  const b = block as Record<string, unknown> & { type: string };
  const item = (head?: string, body?: string) => `<li><strong>${escape(head ?? "")}</strong> ${escape(body ?? "")}</li>`;
  if (b.type === "steps")
    return `<ol class="export-list">${(b.steps as { title: string; detail: string }[]).map((s) => item(`${s.title}.`, s.detail)).join("")}</ol>`;
  if (b.type === "timeline")
    return `<ol class="export-list">${(b.events as { when: string; what: string }[]).map((e) => item(`${e.when}:`, e.what)).join("")}</ol>`;
  if (b.type === "flashcards")
    return `<dl class="export-list">${(b.cards as { front: string; back: string }[]).map((c) => `<dt>${escape(c.front ?? "")}</dt><dd>${escape(c.back ?? "")}</dd>`).join("")}</dl>`;
  return "";
}

/** The part as a standalone page: the drawn part inside copies of its
 * ancestors (so the book's theme applies), the app's CSS, no scripts and no
 * controls. */
export function partPage(el: HTMLElement, block: Block, title: string, credit: string): string {
  const clone = el.cloneNode(true) as HTMLElement;
  // A part that was never scrolled into view is still waiting to fade in.
  clone.classList.add("seen");
  clone.querySelectorAll(".block-tools, .export-form, .correct-form, .stale-note, .play-controls, .diagram-tools, script, iframe").forEach((n) => n.remove());
  const list = allItems(block);
  if (list) {
    const card = clone.querySelector<HTMLElement>(".card") ?? clone;
    const keep = [...card.children].filter((c) => c.matches(".kicker, .block-title"));
    card.replaceChildren(...keep);
    card.insertAdjacentHTML("beforeend", list);
  }
  clone.querySelectorAll("button").forEach((b) => {
    const span = document.createElement("span");
    span.className = b.className;
    span.append(...b.childNodes);
    b.replaceWith(span);
  });
  clone.querySelectorAll("input, select, textarea").forEach((n) => n.setAttribute("disabled", ""));
  clone.querySelectorAll("*").forEach((n) => {
    for (const a of [...n.attributes]) if (a.name.startsWith("on")) n.removeAttribute(a.name);
  });
  let body = `${clone.outerHTML}<p class="export-credit">${escape(credit)}</p>`;
  for (let a = el.parentElement; a && a !== document.body; a = a.parentElement) {
    const style = a.getAttribute("style");
    body = `<div class="${escape(a.className)}"${style ? ` style="${escape(style)}"` : ""}>${body}</div>`;
  }
  const css = [...document.styleSheets]
    .map((s) => {
      try {
        return [...s.cssRules].map((r) => r.cssText).join("\n");
      } catch {
        return "";
      }
    })
    .join("\n")
    .replace(/<\/style/gi, "");
  const html = document.documentElement;
  const attrs = [...html.attributes].map((a) => ` ${a.name}="${escape(a.value)}"`).join("");
  // The app paints the book's color on its .cosmos layer, which the page leaves out: paint it on .app.
  // The app's body never scrolls and is not selectable; a saved page must do both.
  return `<!DOCTYPE html><html${attrs}><head><meta charset="utf-8"><title>${escape(title)}</title><style>${css}
html,body{height:auto;overflow:auto}body{margin:0;user-select:text;cursor:auto}.app{background:var(--bg);height:auto;min-height:100vh}.export-credit{font-size:13px;opacity:.75}.export-list{margin:12px 0 0;padding-left:22px;display:grid;gap:8px;line-height:1.55}.export-list dt{font-weight:600;margin-top:8px}.export-list dd{margin:2px 0 0}</style></head><body class="${escape(document.body.className)}">${body}</body></html>`;
}

/** Below a part: what exporting it carries, and the save button when the
 * part may leave the app. */
export function ExportPart({
  id,
  rights,
  page,
  save: saveFile,
  onClose,
}: {
  id: string;
  rights: ExportRights;
  page: () => string;
  save: (html: string) => Promise<string | null>;
  onClose: () => void;
}) {
  const [busy, setBusy] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => box.current?.focus(), []);
  const [done, setDone] = useState("");
  const [error, setError] = useState("");
  const kind = partKind(rights.kind);
  const go = async () => {
    if (busy) return;
    setError("");
    setBusy(true);
    try {
      const path = await saveFile(page());
      if (path) setDone(path);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };
  return (
    <div className="export-form" id={id} role="region" aria-label={`Export this ${kind.toLowerCase()}`} tabIndex={-1} ref={box}>
      <p className="kicker">Export this part</p>
      <p>
        {kind}, as a web page that opens in any browser. Quoted book text inside:{" "}
        {rights.passages
          ? `${rights.passages} ${rights.passages === 1 ? "passage" : "passages"}, ${rights.quoted_words} words, each with its page.`
          : "none."}
      </p>
      {!rights.allowed && (
        <p className="export-blocked" role="alert">
          This part can't be exported. {rights.reason}
        </p>
      )}
      {done && (
        <p role="status" className="muted">
          Saved to {done}
        </p>
      )}
      {error && <p role="alert">{error}</p>}
      <div className="row">
        {rights.allowed && !done && (
          <button className="btn primary" disabled={busy} onClick={go}>
            {busy ? <Loader2 size={12} className="spin" /> : <Download size={12} />} Save as a web page
          </button>
        )}
        <button className="btn ghost" onClick={onClose}>
          {done ? "Close" : "Cancel"}
        </button>
      </div>
    </div>
  );
}

export const exportApi = (bookId: string, chapter: number, concept: number, readFirst: boolean) => ({
  preview: (index: number) => api.partExportPreview(bookId, chapter, concept, index, readFirst),
  save: (index: number, html: string) => api.exportLessonPart(bookId, chapter, concept, index, readFirst, html),
});
