import Help from "./Help";
import Start from "./Start";
import {
  ArrowDown,
  ArrowUp,
  BookX,
  CircleHelp,
  Eye,
  EyeOff,
  GitBranch,
  Lock,
  Pencil,
  RotateCcw,
  Sparkles,
  Trash2,
  TriangleAlert,
  X,
  type LucideIcon,
} from "lucide-react";
import { useEffect, useState } from "react";
import { KeptBack } from "./Privacy";
import { api, type GapKind, type LearningPath, type PathEdit, type PathStepView } from "./api";
import { BookWorld, Cover } from "./App";
import { Constellation } from "./Charts";
import { count } from "./Copy";
import { MASTERY_LABEL } from "./Lesson";
import { Phase } from "./Phase";

/** Most urgent first: what evidence says is shaky, then what blocks later steps. */
const GAP_ORDER: GapKind[] = ["weakness", "prerequisite", "unassessed", "missing_source"];
const GAP_ICON: Record<GapKind, LucideIcon> = {
  weakness: TriangleAlert,
  prerequisite: Lock,
  unassessed: CircleHelp,
  missing_source: BookX,
};
const GAP_LABEL: Record<GapKind, [string, string]> = {
  weakness: ["Needs practice", "Your answers or checks show it hasn't settled."],
  prerequisite: ["Needed for later steps", "Later steps build on these, and they aren't demonstrated yet."],
  unassessed: ["Read", "No evidence either way until you take a short check."],
  missing_source: ["Not covered by your books", "Your library has nothing on these, so the path can't teach them from a source."],
};

/*
 * Learning paths (M03): an objective becomes concepts from your books,
 * prerequisites first. Reorder, skip, remove, branch or reset; each step shows
 * what the evidence says, and the path resumes where you left it. Global view,
 * so it stays in the cosmic shell; opening a step enters that book's world.
 */

export function Paths({
  onOpen,
  onHue,
  onLibrary,
  fail,
  failOrSetup,
}: {
  onLibrary: () => void;
  onOpen: (step: PathStepView) => void;
  onHue: () => void;
  fail: (e: unknown) => void;
  failOrSetup: (e: unknown) => void;
}) {
  const [paths, setPaths] = useState<LearningPath[] | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [objective, setObjective] = useState("");
  const [building, setBuilding] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [editing, setEditing] = useState(false);

  useEffect(() => {
    onHue();
    const load = () => void api.learningPaths().then(setPaths, fail);
    // A new path can take the place of the one shown: ask again before deleting.
    const saved = () => (setDeleting(false), load());
    load();
    window.addEventListener("paths-saved", saved);
    return () => window.removeEventListener("paths-saved", saved);
  }, [fail, onHue]);

  const build = async () => {
    setBuilding(true);
    try {
      const [all, leftOut] = await api.createPath(objective);
      setPaths(all);
      setSelected(all[0]?.id ?? null);
      setEditing(false);
      setObjective("");
      if (leftOut) fail("Your learning path was saved. It leaves out a book removed while the AI worked.");
    } catch (e) {
      failOrSetup(e);
    } finally {
      setBuilding(false);
    }
  };

  const edit = (id: string, e: PathEdit) =>
    api.editPath(id, e).then((all) => {
      setPaths(all);
      if (e.kind === "branch") setSelected(all[all.findIndex((p) => p.id === id) + 1]?.id ?? id);
      if (e.kind === "delete") {
        setSelected(null);
        setEditing(false);
        // The button that had the focus is gone.
        document.getElementById("path-objective")?.focus();
      }
      // Another path takes the place of the one shown: ask again before deleting it.
      if (e.kind === "branch" || e.kind === "delete") setDeleting(false);
    }, fail);

  if (!paths) return <div className="reader-loading">Loading paths…</div>;
  const path = paths.find((p) => p.id === selected) ?? paths[0];

  const move = (p: LearningPath, i: number, by: number) => {
    const order = p.steps.map((s) => s.concept);
    [order[i], order[i + by]] = [order[i + by], order[i]];
    edit(p.id, { kind: "order", concepts: order });
  };

  const next = path?.steps.find((s) => s.concept === path.next);

  return (
    <div className="page paths">
      <div className="hero">
        <h1>Learning paths <Help of="paths" /></h1>
        <p>Say what you want to be able to do. The path picks concepts from your mapped chapters and puts what each one needs first.</p>
      </div>

      <form
        className="path-new"
        onSubmit={(e) => {
          e.preventDefault();
          if (objective.trim() && !building) build();
        }}
      >
        <label htmlFor="path-objective" className="sr-only">
          Your objective
        </label>
        <input
          id="path-objective"
          className="path-input"
          placeholder="For example: negotiate without giving up what matters"
          maxLength={300}
          value={objective}
          onChange={(e) => setObjective(e.target.value)}
        />
        <button className="btn primary" disabled={!objective.trim() || building}>
          <Sparkles size={14} /> {building ? "Building…" : "Build path"}
        </button>
      </form>

      <KeptBack />
      {!path && <Start title="No paths yet" then="Come back here, say what you want to be able to do and press Build path" onLibrary={onLibrary} />}

      <div className={`path-layout${paths.length > 1 ? "" : " alone"}`}>
        {paths.length > 1 && (
          <div className="path-list" role="group" aria-label="Your paths">
            {paths.map((p) => (
              <button
                key={p.id}
                className={p.id === path?.id ? "on" : ""}
                aria-pressed={p.id === path?.id}
                onClick={() => (setSelected(p.id), setDeleting(false), setEditing(false))}
              >
                <strong>{p.name}</strong>
                <Constellation filled={p.steps.filter((s) => !s.skipped && !s.gone).map((s) => s.mastery === "demonstrated")} seed={p.id} />
                <span className="muted">
                  {p.parent && <GitBranch size={12} aria-label="Branch," />} {p.done} of {count(p.active, "step")}
                </span>
              </button>
            ))}
          </div>
        )}

      {path && (
        <section aria-labelledby="path-title">
          <div className="path-head">
            <div>
              <h2 id="path-title">{path.name}</h2>
              <p className="muted">
                {path.active ? `${path.done} of ${count(path.active, "step")} demonstrated` : "No steps on this path"}
                {path.parent ? `, branched from ${paths.find((p) => p.id === path.parent)?.name ?? "a deleted path"}` : ""}
              </p>
            </div>
            <button className="btn" aria-expanded={editing} onClick={() => (setEditing(!editing), setDeleting(false))}>
              {editing ? "Done" : <><Pencil size={13} /> Edit path</>}
            </button>
          </div>

          {editing && (
            <div className="path-actions">
              <button className="btn ghost" onClick={() => edit(path.id, { kind: "branch" })}>
                <GitBranch size={14} /> Branch
              </button>
              <button className="btn ghost" onClick={() => edit(path.id, { kind: "reset" })}>
                <RotateCcw size={14} /> Reset to suggested order
              </button>
              {deleting ? (
                // This button appears under the pointer: the second click of a double click, or a held key, must not delete.
                <button
                  key="delete"
                  className="btn danger"
                  autoFocus
                  onKeyDown={(e) => e.repeat && e.preventDefault()}
                  onClick={(e) => e.detail < 2 && edit(path.id, { kind: "delete" })}
                >
                  <Trash2 size={14} /> Delete this path
                </button>
              ) : (
                <button key="ask" className="btn ghost" onClick={() => setDeleting(true)}>
                  <Trash2 size={14} /> Delete path…
                </button>
              )}
            </div>
          )}

          {next && !editing && (
            <BookWorld key={next.book_id} bookId={next.book_id} className="resume-main next-step">
              <Cover bookId={next.book_id} title={next.book_title} />
              <div className="resume-text">
                <p className="resume-book">Next, from {next.book_title}</p>
                <h3>{next.title}</h3>
                <p className="resume-chapter">{next.reason}</p>
                <button className="btn primary" onClick={() => openStep(path, next)}>
                  Continue
                </button>
              </div>
            </BookWorld>
          )}

          {path.problems.length > 0 && (
            <div className="path-warn" role="status">
              <TriangleAlert size={16} aria-hidden />
              <div>
              {path.problems.map(([step, pre]) => (
                <p key={step + pre}>
                  "{step}" now comes before "{pre}", which it needs.
                </p>
              ))}
              </div>
            </div>
          )}

          <ol className="path-steps">
            {path.steps.map((s, i) => (
              <li
                key={s.concept}
                className={`path-step ${s.mastery}${s.skipped || s.gone ? " off" : ""}${s.concept === path.next ? " next" : ""}`}
              >
                <span className="path-node">
                  <Phase mastery={s.mastery} size={22} label={false} />
                </span>
                <button className="path-open" disabled={s.gone || s.skipped} onClick={() => openStep(path, s)}>
                  <strong>{s.title}</strong>
                  <span className="muted">{s.gone ? "No longer in your library" : `${s.book_title}: ${s.reason}`}</span>
                </button>
                <span className="path-state">{s.skipped ? "Skipped" : MASTERY_LABEL[s.mastery]}</span>
                {editing && <span className="path-tools">
                  <button
                    className="btn ghost icon-btn"
                    aria-label={`Move "${s.title}" up`}
                    disabled={i === 0}
                    onClick={() => move(path, i, -1)}
                  >
                    <ArrowUp size={14} />
                  </button>
                  <button
                    className="btn ghost icon-btn"
                    aria-label={`Move "${s.title}" down`}
                    disabled={i === path.steps.length - 1}
                    onClick={() => move(path, i, 1)}
                  >
                    <ArrowDown size={14} />
                  </button>
                  <button
                    className="btn ghost icon-btn"
                    aria-label={s.skipped ? `Restore "${s.title}"` : `Skip "${s.title}"`}
                    onClick={() => edit(path.id, { kind: "skip", concept: s.concept, skipped: !s.skipped })}
                  >
                    {s.skipped ? <Eye size={14} /> : <EyeOff size={14} />}
                  </button>
                  <button
                    className="btn ghost icon-btn"
                    aria-label={`Remove "${s.title}" from this path`}
                    onClick={() => edit(path.id, { kind: "remove", concept: s.concept })}
                  >
                    <X size={14} />
                  </button>
                </span>}
              </li>
            ))}
          </ol>

          {path.gaps.length > 0 && (
            <section className="path-gaps" aria-labelledby="gaps-title">
              <h2 id="gaps-title">Gaps</h2>
              <p className="muted">What stands between you and this objective, from what you have read, answered and checked.</p>
              {GAP_ORDER.map((kind) => {
                const gaps = path.gaps.filter((g) => g.kind === kind);
                if (!gaps.length) return null;
                const GapIcon = GAP_ICON[kind];
                return (
                  <div key={kind} id={`gap-${kind}`} className={`gap-group g-${kind}`}>
                    <h3>
                      <GapIcon size={16} className="gap-icon" aria-hidden />
                      {GAP_LABEL[kind][0]} <span className="count">{gaps.length}</span>
                    </h3>
                    <p className="muted">{GAP_LABEL[kind][1]}</p>
                    <ul>
                      {gaps.map((g) => {
                        const step = path.steps.find((s) => s.concept === g.subject);
                        const books = path.missing.find((m) => m.topic === g.subject)?.books ?? [];
                        return (
                          <li key={g.kind + g.subject} className="gap">
                            <div>
                              <strong>{step ? step.title : g.subject}</strong>
                              <p>{g.why}</p>
                              <p className="muted">Why it helps: {g.benefit}</p>
                              {books.length > 0 && (
                                <p className="muted">
                                  Suggested by the AI, not checked:{" "}
                                  {books.map((b) => (b.author ? `${b.title} (${b.author})` : b.title)).join(", ")}.
                                </p>
                              )}
                            </div>
                            {step && (
                              <button className="btn ghost" onClick={() => openStep(path, step)}>
                                {kind === "unassessed" ? "Check it" : kind === "weakness" ? "Revisit" : "Learn it"}
                              </button>
                            )}
                          </li>
                        );
                      })}
                    </ul>
                  </div>
                );
              })}
            </section>
          )}
        </section>
      )}
      </div>
    </div>
  );

  function openStep(p: LearningPath, s: PathStepView) {
    api.editPath(p.id, { kind: "open", concept: s.concept }).catch(() => {});
    onOpen(s);
  }
}
