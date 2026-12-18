import { BookOpen, Check, History, Loader2, PenLine, Plus, RefreshCw, Sparkles, Trash2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import {
  api,
  changeLabel,
  type Comic,
  type ComicCharacter,
  type ComicLine,
  type ComicPanel,
  type ComicRecord,
  type ComicSetting,
} from "./api";

/*
 * V04: a short comic for one concept. The model writes the storyboard; the
 * learner approves it before anything is drawn; the panels are drawn here
 * from each character's look, in the book's own colors (VD01), so the same
 * character looks the same in every panel and every comic of the book.
 * Text stays real text (captions and dialogue), the art is decoration.
 */

const CLOTHES = ["#c8553d", "#3d7cc8", "#4f9d69", "#c89b3d", "#8a5ac8", "#3da8a8"];
const SKIN = ["#e9c3a0", "#c99a74", "#8d5e3c"];
const HAIR = ["#2b2118", "#6b4423", "#1f2430", "#8c6a3f"];

function Figure({ c, x }: { c: ComicCharacter; x: number }) {
  const { look } = c;
  const body = CLOTHES[look.color % CLOTHES.length];
  // From the name, not the cast order, so a character looks the same in every comic.
  const seed = [...c.name.toLowerCase()].reduce((h, ch) => (h * 31 + ch.codePointAt(0)!) >>> 0, 7);
  const skin = SKIN[seed % SKIN.length];
  const hair = HAIR[(seed >>> 4) % HAIR.length];
  const face = x < 150 ? 1 : -1;
  return (
    <g transform={`translate(${x} 0)`}>
      <path d="M-22 176 Q-24 124 0 118 Q24 124 22 176 Z" fill={body} />
      {look.extra === "scarf" && <rect x={-14} y={114} width={28} height={8} rx={4} fill="var(--accent)" />}
      <circle cx={0} cy={96} r={17} fill={skin} />
      {look.hair !== "none" && <path d="M-17 94 Q-16 76 0 76 Q16 76 17 94 Q8 84 -17 94 Z" fill={hair} />}
      {look.hair === "long" && <path d="M-17 92 L-19 118 L-11 116 L-12 96 Z M17 92 L19 118 L11 116 L12 96 Z" fill={hair} />}
      {look.hair === "bun" && <circle cx={0} cy={74} r={7} fill={hair} />}
      <circle cx={6 * face - 4} cy={97} r={1.8} fill="#222" />
      <circle cx={6 * face + 4} cy={97} r={1.8} fill="#222" />
      {look.extra === "glasses" && (
        <g fill="none" stroke="#222" strokeWidth={1.4}>
          <circle cx={6 * face - 4} cy={97} r={4} />
          <circle cx={6 * face + 4} cy={97} r={4} />
        </g>
      )}
      {look.extra === "hat" && (
        <g fill="var(--fg-2)">
          <rect x={-22} y={78} width={44} height={4} rx={2} />
          <rect x={-13} y={62} width={26} height={18} rx={3} />
        </g>
      )}
    </g>
  );
}

function Backdrop({ setting }: { setting: ComicSetting }) {
  const line = { fill: "none", stroke: "var(--line)", strokeWidth: 2 } as const;
  const soft = "var(--surface-hover)";
  switch (setting) {
    case "office":
      return (
        <g>
          <rect x={196} y={130} width={96} height={8} rx={2} fill={soft} />
          <rect x={204} y={138} width={6} height={38} fill={soft} />
          <rect x={278} y={138} width={6} height={38} fill={soft} />
          <rect x={220} y={30} width={60} height={40} rx={3} {...line} />
        </g>
      );
    case "field":
      return <path d="M0 150 Q70 120 150 146 T300 136 L300 200 L0 200 Z" fill={soft} />;
    case "camp":
      return (
        <g fill={soft}>
          <path d="M200 150 L236 96 L272 150 Z" />
          <path d="M30 150 L56 112 L82 150 Z" />
        </g>
      );
    case "road":
      return <path d="M110 200 L146 120 L154 120 L190 200 Z" fill={soft} />;
    case "hall":
      return (
        <g fill={soft}>
          {[24, 104, 184, 264].map((x) => (
            <rect key={x} x={x} y={24} width={14} height={152} rx={3} />
          ))}
        </g>
      );
    case "market":
      return (
        <g>
          <path d="M180 60 L300 60 L300 78 L180 78 Z" fill={soft} />
          {[180, 210, 240, 270].map((x) => (
            <path key={x} d={`M${x} 78 q15 14 30 0`} fill={soft} />
          ))}
        </g>
      );
    case "night":
      return (
        <g>
          <circle cx={250} cy={40} r={14} fill="var(--accent)" opacity={0.8} />
          {[
            [40, 30],
            [90, 52],
            [180, 24],
            [140, 60],
          ].map(([x, y]) => (
            <circle key={`${x}`} cx={x} cy={y} r={1.6} fill="var(--fg-2)" />
          ))}
        </g>
      );
    default:
      return <rect x={212} y={28} width={56} height={46} rx={4} {...line} />;
  }
}

/** One panel's art: the backdrop and the characters who speak in it. */
function Art({ comic, panel }: { comic: Comic; panel: ComicPanel }) {
  const speakers = [...new Set(panel.lines.map((l) => l.speaker))];
  const xs = speakers.length === 1 ? [150] : speakers.length === 2 ? [95, 205] : [70, 150, 230];
  return (
    <svg viewBox="0 0 300 200" className={`comic-art s-${panel.setting}`} aria-hidden>
      <rect width={300} height={200} className="comic-sky" />
      <Backdrop setting={panel.setting} />
      <line x1={0} y1={176} x2={300} y2={176} stroke="var(--line)" strokeWidth={2} />
      {speakers.map((name, i) => {
        const at = comic.cast.findIndex((c) => c.name === name);
        return at < 0 ? null : <Figure key={name} c={comic.cast[at]} x={xs[i]} />;
      })}
    </svg>
  );
}

function PanelView({
  comic,
  panel,
  n,
  onSource,
  onEdit,
}: {
  comic: Comic;
  panel: ComicPanel;
  n: number;
  onSource: (page?: number | null, find?: string) => void;
  onEdit?: () => void;
}) {
  const speakers = [...new Set(panel.lines.map((l) => l.speaker))];
  const ev = panel.evidence[0];
  return (
    <figure className="comic-panel">
      <div className="comic-frame">
        <Art comic={comic} panel={panel} />
        {panel.caption && <p className="comic-caption">{panel.caption}</p>}
        <span className="comic-n" aria-hidden>
          {n}
        </span>
      </div>
      <div className="comic-lines">
        {panel.lines.map((l, i) => (
          <p key={i} className={`comic-bubble at-${speakers.indexOf(l.speaker)}-of-${speakers.length}`}>
            <strong>{l.speaker}:</strong> {l.text}
          </p>
        ))}
      </div>
      <div className="comic-foot">
        {ev ? (
          <button className="badge link" title={`“${ev.text}”`} onClick={() => onSource(ev.page, ev.text)}>
            <BookOpen size={11} /> {ev.page != null ? `Page ${ev.page}` : "In the chapter"}
          </button>
        ) : (
          <span className="badge">No passage</span>
        )}
        {onEdit && (
          <button className="btn ghost" onClick={onEdit} aria-label={`Edit panel ${n}`} data-edit={panel.id}>
            <PenLine size={12} /> Edit
          </button>
        )}
      </div>
    </figure>
  );
}

function PanelEditor({
  comic,
  panel,
  onSave,
  onCancel,
}: {
  comic: Comic;
  panel: ComicPanel;
  onSave: (caption: string, lines: ComicLine[]) => Promise<void>;
  onCancel: () => void;
}) {
  const [caption, setCaption] = useState(panel.caption);
  const [lines, setLines] = useState<ComicLine[]>(panel.lines);
  const [busy, setBusy] = useState(false);
  const set = (i: number, part: Partial<ComicLine>) => setLines(lines.map((l, j) => (j === i ? { ...l, ...part } : l)));
  return (
    <form
      className="comic-panel comic-editor"
      onSubmit={(e) => {
        e.preventDefault();
        setBusy(true);
        onSave(
          caption,
          lines.filter((l) => l.text.trim()),
        ).finally(() => setBusy(false));
      }}
    >
      <label>
        <span className="muted">Caption</span>
        <textarea value={caption} onChange={(e) => setCaption(e.target.value)} rows={2} autoFocus />
      </label>
      {lines.map((l, i) => (
        <div className="comic-line-edit" key={i}>
          <select aria-label={`Speaker of line ${i + 1}`} value={l.speaker} onChange={(e) => set(i, { speaker: e.target.value })}>
            {comic.cast.map((c) => (
              <option key={c.name}>{c.name}</option>
            ))}
          </select>
          <input aria-label={`Line ${i + 1}`} value={l.text} onChange={(e) => set(i, { text: e.target.value })} />
          <button
            type="button"
            className="btn ghost"
            aria-label={`Remove line ${i + 1}`}
            onClick={() => setLines(lines.filter((_, j) => j !== i))}
          >
            <Trash2 size={12} />
          </button>
        </div>
      ))}
      <div className="row">
        {lines.length < 3 && (
          <button
            type="button"
            className="btn ghost"
            onClick={() => setLines([...lines, { speaker: comic.cast[0].name, text: "" }])}
          >
            <Plus size={12} /> Add a line
          </button>
        )}
        <button className="btn primary" disabled={busy}>
          {busy ? <Loader2 size={12} className="spin" /> : <Check size={12} />} Save this panel
        </button>
        <button type="button" className="btn ghost" onClick={onCancel}>
          Cancel
        </button>
      </div>
    </form>
  );
}

export function ComicSection({
  bookId,
  chapter,
  concept,
  onSource,
  fail,
}: {
  bookId: string;
  chapter: number;
  concept: number;
  onSource: (page?: number | null, find?: string) => void;
  fail: (e: unknown) => void;
}) {
  const [rec, setRec] = useState<ComicRecord | null | undefined>(undefined);
  const [busy, setBusy] = useState<"plan" | "approve" | null>(null);
  const [editing, setEditing] = useState<string | null>(null);
  const [history, setHistory] = useState<{ change: string; at: string; approved: boolean }[] | null>(null);
  const [status, setStatus] = useState("");
  // The parent remounts this per concept (key); answers that land after that are dropped.
  const live = useRef(true);
  const lastEdited = useRef<string | null>(null);
  useEffect(() => {
    live.current = true;
    api.comic(bookId, chapter, concept).then(
      (r) => live.current && setRec(r),
      () => live.current && setRec(null),
    );
    return () => void (live.current = false);
  }, [bookId, chapter, concept]);
  // After the editor closes, focus goes back to that panel's Edit button.
  useEffect(() => {
    if (editing || !lastEdited.current) return;
    document.querySelector<HTMLElement>(`[data-edit="${lastEdited.current}"]`)?.focus();
    lastEdited.current = null;
  }, [editing]);
  const show = (r: ComicRecord) => {
    if (!live.current) return;
    setRec(r);
    setHistory(null);
    setEditing(null);
    setStatus(r.change);
  };
  const run = (kind: "plan" | "approve", p: Promise<ComicRecord>) => {
    setBusy(kind);
    setStatus(kind === "plan" ? "Writing the storyboard" : "");
    p.then(show, (e) => live.current && (setStatus(""), fail(e))).finally(() => live.current && setBusy(null));
  };
  const edit = (id: string | null) => {
    if (id === null) lastEdited.current = editing;
    setEditing(id);
  };
  if (rec === undefined) return null;
  const comic = rec?.comic;
  return (
    <div className="card comic">
      <p role="status" className="sr-only">
        {status}
      </p>
      <div className="kicker">Comic</div>
      <h2 className="block-title">{comic ? comic.title : "Learn it as a comic"}</h2>
      {!comic && (
        <>
          <p className="muted">
            A short made-up story that acts out this concept, each panel tied to a passage of the chapter. You see the storyboard
            first and approve it before anything is drawn. The panels are drawn on this computer, with no image service and no
            cost.
          </p>
          <button className="btn primary" disabled={!!busy} onClick={() => run("plan", api.planComic(bookId, chapter, concept))}>
            {busy ? <Loader2 size={13} className="spin" /> : <Sparkles size={13} />}{" "}
            {busy ? "Writing the storyboard…" : "Plan a storyboard"}
          </button>
        </>
      )}
      {comic && (
        <>
          <div className="comic-meta">
            <span className="badge accent">Fictional story</span>
            {comic.cast.map((c) => (
              <span key={c.name} className="badge" title={c.role}>
                <i className="comic-swatch" style={{ background: CLOTHES[c.look.color % CLOTHES.length] }} aria-hidden /> {c.name}
                , {c.role}
              </span>
            ))}
          </div>
          {!rec.approved ? (
            <>
              <p className="muted">
                Storyboard, not drawn yet. Check the story and its passages, then approve it to draw the panels.
              </p>
              <ol className="storyboard">
                {comic.panels.map((p) => (
                  <li key={p.id}>
                    <strong>{p.caption}</strong> <span className="muted">({p.setting})</span>
                    {p.lines.map((l, i) => (
                      <div key={i}>
                        {l.speaker}: {l.text}
                      </div>
                    ))}
                    {p.evidence[0] && (
                      <button className="badge link" onClick={() => onSource(p.evidence[0].page, p.evidence[0].text)}>
                        <BookOpen size={11} /> “{p.evidence[0].text}”
                      </button>
                    )}
                  </li>
                ))}
              </ol>
              <div className="row">
                <button
                  className="btn primary"
                  disabled={!!busy}
                  onClick={() => run("approve", api.approveComic(bookId, chapter, concept, rec.at))}
                >
                  <Check size={13} /> Approve and draw
                </button>
                <button
                  className="btn ghost"
                  disabled={!!busy}
                  onClick={() => run("plan", api.planComic(bookId, chapter, concept))}
                >
                  {busy === "plan" ? <Loader2 size={13} className="spin" /> : <RefreshCw size={13} />} Plan another
                </button>
              </div>
            </>
          ) : (
            <div className="comic-strip">
              {comic.panels.map((p, i) =>
                editing === p.id ? (
                  <PanelEditor
                    key={p.id}
                    comic={comic}
                    panel={p}
                    onCancel={() => edit(null)}
                    onSave={(caption, lines) => {
                      lastEdited.current = p.id;
                      return api.editComicPanel(bookId, chapter, concept, p.id, caption, lines).then(show, fail);
                    }}
                  />
                ) : (
                  <PanelView key={p.id} comic={comic} panel={p} n={i + 1} onSource={onSource} onEdit={() => edit(p.id)} />
                ),
              )}
            </div>
          )}
          <div className="row comic-actions">
            {rec.approved && (
              <button
                className="btn ghost"
                disabled={!!busy}
                onClick={() => run("plan", api.planComic(bookId, chapter, concept))}
              >
                {busy === "plan" ? <Loader2 size={13} className="spin" /> : <RefreshCw size={13} />} New storyboard
              </button>
            )}
            <button
              className="btn ghost"
              aria-expanded={!!history}
              onClick={() => (history ? setHistory(null) : api.comicHistory(bookId, chapter, concept).then(setHistory, fail))}
            >
              <History size={13} /> History
            </button>
          </div>
          {history && (
            <ol className="comic-history">
              {history
                .map((v, i) => ({ ...v, i }))
                .reverse()
                .map((v, n) => (
                  <li key={v.i}>
                    <span>{changeLabel(v.change)}</span>
                    <span className="muted">{v.at ? new Date(v.at).toLocaleString() : ""}</span>
                    {n === 0 ? (
                      <span className="badge good">Current</span>
                    ) : (
                      <button
                        className="btn ghost"
                        aria-label={`Restore: ${changeLabel(v.change)}`}
                        onClick={() => run("approve", api.restoreComic(bookId, chapter, concept, v.i))}
                      >
                        Restore
                      </button>
                    )}
                  </li>
                ))}
            </ol>
          )}
        </>
      )}
    </div>
  );
}
