/*
 * V02 helpers with no React in them, so `node src/steps.ts` can check them:
 * the order a diagram plays in, and the lesson's keyboard shortcuts.
 */

/** Diagram boxes in the order the arrows lead: from the starts (no arrow in, or kind "start"), breadth first, then any box not reached; each start's flow plays out before the next start. */
export function walkOrder(nodes: { id: string; kind?: string | null }[], edges: { from: string; to: string }[]): string[] {
  const into = new Set(edges.map((e) => e.to));
  const starts = nodes.filter((n) => n.kind === "start" || !into.has(n.id)).map((n) => n.id);
  const seen = new Set<string>();
  const order: string[] = [];
  const queue = starts.length ? starts : nodes.slice(0, 1).map((n) => n.id);
  for (const id of [...queue, ...nodes.map((n) => n.id)]) {
    if (seen.has(id)) continue;
    const q = [id];
    seen.add(id);
    while (q.length) {
      const at = q.shift()!;
      order.push(at);
      for (const e of edges) if (e.from === at && !seen.has(e.to)) (seen.add(e.to), q.push(e.to));
    }
  }
  return order;
}

export type LessonAction = "next" | "prev" | "help" | "focus" | "present" | "exit";

/** The lesson's keyboard shortcuts. Typing in a field and other modifiers never trigger one. */
export function lessonKey(e: {
  key: string;
  altKey?: boolean;
  ctrlKey?: boolean;
  metaKey?: boolean;
  field?: boolean;
}): LessonAction | null {
  if (e.field || e.ctrlKey || e.metaKey) return null;
  if (e.altKey) return e.key === "ArrowRight" ? "next" : e.key === "ArrowLeft" ? "prev" : null;
  return ({ "]": "next", "[": "prev", "?": "help", f: "focus", p: "present", Escape: "exit" } as Record<string, LessonAction>)[e.key] ?? null;
}

if ((globalThis as { process?: { argv: string[] } }).process?.argv[1]?.endsWith("steps.ts")) {
  const eq = (a: unknown, b: unknown, what: string) => {
    if (JSON.stringify(a) !== JSON.stringify(b)) throw new Error(`${what}: ${JSON.stringify(a)} != ${JSON.stringify(b)}`);
  };
  // A flowchart with a decision and a loop back.
  const nodes = [{ id: "d", kind: "decision" }, { id: "a", kind: "start" }, { id: "b" }, { id: "e", kind: "end" }, { id: "x" }];
  const edges = [
    { from: "a", to: "b" },
    { from: "b", to: "d" },
    { from: "d", to: "e" },
    { from: "d", to: "b" },
  ];
  eq(walkOrder(nodes, edges), ["a", "b", "d", "e", "x"], "flowchart");
  // A pure cycle has no start: begin at the first box.
  eq(
    walkOrder(
      [{ id: "p" }, { id: "q" }],
      [
        { from: "p", to: "q" },
        { from: "q", to: "p" },
      ],
    ),
    ["p", "q"],
    "cycle",
  );
  eq(walkOrder([], []), [], "empty");
  eq(lessonKey({ key: "]" }), "next", "]");
  eq(lessonKey({ key: "ArrowLeft", altKey: true }), "prev", "alt left");
  eq(lessonKey({ key: "ArrowLeft" }), null, "plain arrow is left to figures");
  eq(lessonKey({ key: "f", field: true }), null, "typing");
  eq(lessonKey({ key: "f", metaKey: true }), null, "cmd f");
  eq(lessonKey({ key: "?" }), "help", "?");
  eq(lessonKey({ key: "p" }), "present", "p");
  eq(lessonKey({ key: "p", field: true }), null, "p while typing");
  console.log("steps ok");
}
