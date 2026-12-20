import { BookOpen, Check, Search, Sparkles, X } from "lucide-react";
import { useState, type CSSProperties, type ReactNode } from "react";
import type { Mastery } from "./api";
import { palette, themeVars } from "./palette";
import { Phase } from "./Phase";
import { Tip } from "./Tip";

/*
 * Component library: the Night Chart design system (docs/design/DESIGN-SYSTEM.md) as it
 * renders in this build, in the shell and in two book worlds. A reference sheet for
 * review, reached from Settings; it changes nothing in the library.
 */

const NIGHT: [number, string][] = [
  [1, "App background"], [2, "Raised background"], [3, "Control at rest"], [4, "Control hover"],
  [5, "Pressed or selected"], [6, "Quiet border"], [7, "Control border"], [8, "Strong border"],
  [9, "Disabled text"], [10, "Tertiary text"], [11, "Secondary text"], [12, "Primary text"],
];
const ROLES: [string, string][] = [
  ["--fill", "Accent fill, one per screen"], ["--accent-ink", "Accent text"], ["--link-line-strong", "Relationship lines"],
  ["--link-ink", "Links between books"], ["--good-ink", "Evidence: good"], ["--bad-ink", "Evidence: problem"],
];
const PHASES: Mastery[] = ["unseen", "explored", "developing", "demonstrated", "review_suggested"];
// Sample cover colors, not real books: one dark cover, one light cover.
const WORLDS = [
  { name: "A dark red cover", pal: palette([128, 26, 30]) },
  { name: "A pale blue cover", pal: palette([150, 190, 222]) },
];

export function Kit() {
  return (
    <section className="page kit">
      <div className="hero">
        <h1>Component library</h1>
      <p className="muted kit-lead">
        Night Chart, the design system for Reading Engine. Outside a book the app is a star chart at night; inside a book it takes
        that book's colors. Every part below reads the same tokens, so it works in both. This is a proposal waiting for review.
      </p>
      </div>

      <h2 className="kit-h">Color</h2>
      <div className="kit-swatches">
        {NIGHT.map(([n, job]) => (
          <div key={n} className="kit-swatch">
            <i style={{ background: `var(--night-${n})` }} />
            <strong>Night {n}</strong>
            <span className="muted">{job}</span>
          </div>
        ))}
      </div>
      <div className="kit-swatches roles">
        {ROLES.map(([v, job]) => (
          <div key={v} className="kit-swatch">
            <i style={{ background: `var(${v})` }} />
            <strong>{v.slice(2)}</strong>
            <span className="muted">{job}</span>
          </div>
        ))}
      </div>

      <h2 className="kit-h">Type</h2>
      <div className="kit-type">
        <p className="t-display-xl">Zero to one</p>
        <p className="t-display-lg">The seven criteria for victory</p>
        <p className="t-display-md">Why copying adds more of the familiar</p>
        <p className="t-read">
          Every moment in business happens only once. The next Bill Gates will not build an operating system, and the next Larry Page
          will not make a search engine. Reading text is Charter at 19 on 29, at most 68 characters a line.
        </p>
        <p className="t-ui">Interface text is the system face at 13 on 18. Secondary text steps down in color, not in size.</p>
        <p className="t-caption muted">Captions are 11 on 14, the smallest size used.</p>
      </div>

      <h2 className="kit-h">Space, shape and motion</h2>
      <div className="kit-row">
        {[4, 8, 12, 16, 24, 32, 48, 64].map((n) => (
          <span key={n} className="kit-space">
            <i style={{ width: n, height: n }} />
            {n}
          </span>
        ))}
      </div>
      <div className="kit-row">
        {[["xs", "Badges"], ["sm", "Buttons, fields"], ["md", "Panels, dialogs"]].map(([r, use]) => (
          <span key={r} className="kit-radius" style={{ borderRadius: `var(--radius-${r})` }}>
            {use}
          </span>
        ))}
      </div>
      <Motion />

      <h2 className="kit-h">Components in the shell</h2>
      <Components />

      {WORLDS.map((w) => (
        <div key={w.name}>
          <h2 className="kit-h">The same components inside a book: {w.name.toLowerCase()}</h2>
          <div className={`book-world ${w.pal.light ? "on-light" : ""}`} style={themeVars(w.pal) as CSSProperties}>
            <Components />
          </div>
        </div>
      ))}
    </section>
  );
}

function Motion() {
  const [on, setOn] = useState(false);
  return (
    <div className="kit-row">
      <button className="btn" onClick={() => setOn(!on)}>
        Play the motion tokens
      </button>
      {["quick", "base", "slow", "world"].map((d) => (
        <span key={d} className="kit-motion">
          <i style={{ transitionDuration: `var(--dur-${d})`, transform: on ? "translateX(100px)" : "none" }} />
          {d}
        </span>
      ))}
    </div>
  );
}

function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className="kit-group">
      <h3>{title}</h3>
      <div className="kit-row">{children}</div>
    </div>
  );
}

function Components() {
  const [seg, setSeg] = useState("lesson");
  const [sw, setSw] = useState(true);
  return (
    <div className="kit-components">
      <Group title="Buttons">
        <button className="btn primary">Map this chapter</button>
        <button className="btn">Show original text</button>
        <button className="btn ghost">History</button>
        <button className="btn ghost icon-btn" aria-label="Search">
          <Search size={15} />
        </button>
        <button className="btn" disabled>
          Regenerate
        </button>
      </Group>
      <Group title="Choices">
        <div className="segmented" role="radiogroup" aria-label="View">
          {["lesson", "original", "both"].map((v) => (
            <button key={v} role="radio" aria-checked={seg === v} className={seg === v ? "on" : ""} onClick={() => setSeg(v)}>
              {v[0].toUpperCase() + v.slice(1)}
            </button>
          ))}
        </div>
        <label className="switch-row kit-switch">
          <span>Review reminders</span>
          <input type="checkbox" className="switch" checked={sw} onChange={(e) => setSw(e.target.checked)} />
        </label>
        <button className="chip on">Strategy</button>
        <button className="chip">History</button>
      </Group>
      <Group title="Fields">
        <label className="field kit-field">
          <span>Learning objective</span>
          <input defaultValue="Understand competitive strategy" />
        </label>
        <label className="field kit-field">
          <span>Daily review time</span>
          <input disabled defaultValue="Off" />
        </label>
      </Group>
      <Group title="Evidence">
        {PHASES.map((m) => (
          <Phase key={m} mastery={m} />
        ))}
      </Group>
      <Group title="Badges and help">
        <span className="badge">Page 5</span>
        <span className="badge good">
          <Check size={12} /> Saved
        </span>
        <span className="badge warn">Standard lesson</span>
        <span className="badge ai">
          <Sparkles size={12} /> Written by AI
        </span>
        <Tip text="Tooltips are short, dark on light, and appear after a pause.">
          <button className="btn ghost">Hover for a tooltip</button>
        </Tip>
      </Group>
      <Group title="Relationships">
        <Constellation />
      </Group>
      <Group title="Book evidence">
        <blockquote className="kit-quote">
          The art of war is of vital importance to the state.
          <cite>
            <BookOpen size={12} /> Page 1
          </cite>
        </blockquote>
      </Group>
      <Group title="Messages">
        <p className="problem kit-msg">The local model stopped before finishing. Try again, or pick a smaller depth.</p>
        <div className="toast info kit-msg">
          <span>Saved. New lessons will use it.</span>
          <button aria-label="Dismiss">
            <X size={14} />
          </button>
        </div>
      </Group>
    </div>
  );
}

/** Relationships are drawn the same way everywhere: a hairline between ring nodes. */
function Constellation() {
  const nodes = [
    { x: 90, y: 52, t: "Every moment happens once" },
    { x: 250, y: 22, t: "Zero to one" },
    { x: 410, y: 60, t: "Last mover advantage" },
  ];
  return (
    <svg className="constellation" width="500" height="90" role="img" aria-label="Zero to one builds on every moment happens once, and leads to last mover advantage">
      {nodes.slice(1).map((n, i) => (
        <line key={i} x1={nodes[i].x} y1={nodes[i].y} x2={n.x} y2={n.y} />
      ))}
      {nodes.map((n) => (
        <g key={n.t}>
          <circle cx={n.x} cy={n.y} r={4.5} />
          <text x={n.x} y={n.y + 20} textAnchor="middle">
            {n.t}
          </text>
        </g>
      ))}
    </svg>
  );
}
