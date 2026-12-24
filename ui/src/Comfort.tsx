import * as ToggleGroup from "@radix-ui/react-toggle-group";
import { Type } from "lucide-react";
import { Fragment, useEffect, useId, useRef, useState, type ReactNode } from "react";

/** Comfort: text size, line spacing, a warm paper theme and motion (V02), and the app's theme and density. */
type Comfort = { size: string; spacing: string; paper: boolean; motion?: string; theme?: string; density?: string; hidden?: string[] };

const SIZES: Record<string, number> = { S: 0.9, M: 1, L: 1.12, XL: 1.25 };
const SPACING: Record<string, number> = { Compact: 0.9, Normal: 1, Relaxed: 1.18 };
const KEY = "comfort";

function load(): Comfort {
  try {
    return { size: "M", spacing: "Normal", paper: false, ...JSON.parse(localStorage.getItem(KEY) ?? "{}") };
  } catch {
    return { size: "M", spacing: "Normal", paper: false };
  }
}

/** Put the settings on the root element, where the lesson and reader CSS read them. */
export function applyComfort(c: Comfort = load()) {
  const root = document.documentElement;
  root.style.setProperty("--read-scale", String(SIZES[c.size] ?? 1));
  root.style.setProperty("--read-leading", String(SPACING[c.spacing] ?? 1));
  root.classList.toggle("paper", c.paper);
  // The pages outside a book; a book keeps its cover's colors.
  root.classList.toggle("light", c.theme === "Light");
  root.classList.toggle("dense", c.density === "Compact");
  // "Reduced" drops movement everywhere; "System" follows the OS setting.
  if (c.motion === "Reduced") root.dataset.motion = "reduce";
  else delete root.dataset.motion;
  window.dispatchEvent(new Event("motionpref"));
}

/**
 * `onCloseAutoFocus` for a Dialog.Content: closing gives the focus back to where it was.
 * Radix does this only for a dialog opened by its own trigger. If that place goes away, with a
 * removed book or a page that closes, the library button gets it.
 */
export function useFocusBack() {
  const [from] = useState(() => document.activeElement as HTMLElement | null);
  return (e: Event) => {
    e.preventDefault();
    // Settings opens the guide: the new dialog has the focus by now and keeps it.
    const open = [...document.querySelectorAll('[role="dialog"][data-state="open"]')];
    if (!from || from === document.body || open.some((d) => !d.contains(from))) return;
    const home = document.querySelector<HTMLElement>(".brand");
    (from.isConnected ? from : home)?.focus();
    // shortcut: one look after the page change and the list reload, watch the element if those get slower.
    setTimeout(() => document.activeElement === document.body && home?.focus(), 700);
  };
}

/** A button with a small panel under it. Escape closes the panel and gives the focus back; a click outside closes it too. */
export function Pop({ name, label, children }: { name: string; label: ReactNode; children: (close: () => void) => ReactNode }) {
  const [open, setOpen] = useState(false);
  const panelId = useId();
  const box = useRef<HTMLDivElement>(null);
  const close = () => {
    setOpen(false);
    box.current?.querySelector("button")?.focus();
  };

  useEffect(() => {
    if (!open) return;
    // Focus moves in, so the page's own shortcuts leave Escape to the panel. WebKit does not
    // focus a clicked button; tabIndex on the panel keeps the focus inside there.
    box.current?.querySelector<HTMLElement>(".comfort-pop button")?.focus();
    const away = (e: PointerEvent) => box.current?.contains(e.target as Node) || setOpen(false);
    const esc = (e: KeyboardEvent) => e.key === "Escape" && close();
    window.addEventListener("pointerdown", away);
    window.addEventListener("keydown", esc);
    return () => {
      window.removeEventListener("pointerdown", away);
      window.removeEventListener("keydown", esc);
    };
  }, [open]);

  return (
    <div className="comfort" ref={box}>
      <button
        className={`btn ghost ${open ? "on" : ""}`}
        aria-expanded={open}
        aria-haspopup="dialog"
        aria-controls={open ? panelId : undefined}
        aria-label={name}
        onClick={() => setOpen(!open)}
      >
        {label}
      </button>
      {open && (
        <div id={panelId} className="comfort-pop" role="dialog" tabIndex={-1} aria-label={name}>
          {children(close)}
        </div>
      )}
    </div>
  );
}

export function useComfort() {
  const [c, setC] = useState(load);
  // The reader's Text menu stays up behind Settings, so both read what is stored.
  useEffect(() => {
    const sync = () => setC(load());
    window.addEventListener("motionpref", sync);
    return () => window.removeEventListener("motionpref", sync);
  }, []);
  const change = (next: Partial<Comfort>) => {
    const merged = { ...load(), ...next };
    localStorage.setItem(KEY, JSON.stringify(merged));
    applyComfort(merged);
  };
  return [c, change] as const;
}

function choice(label: string, value: string, options: string[], set: (v: string) => void) {
  return (
    <div className="comfort-row">
      <span className="muted">{label}</span>
      <ToggleGroup.Root className="seg" type="single" aria-label={label} value={value} onValueChange={(v) => v && set(v)}>
        {options.map((o) => (
          <ToggleGroup.Item key={o} value={o}>
            {o}
          </ToggleGroup.Item>
        ))}
      </ToggleGroup.Root>
    </div>
  );
}

const HOME_PARTS = [
  ["continue", "Continue learning"],
  ["review", "Review reminder"],
  ["comics", "Comic shelf"],
];

/** The Appearance page of Settings. */
export function Appearance() {
  const [c, change] = useComfort();
  return (
    <>
      <h3>Appearance</h3>
      <p className="sub">Theme and density apply to the whole app. Inside a book the colors still come from its cover.</p>
      {choice("Theme", c.theme ?? "Dark", ["Dark", "Light"], (theme) => change({ theme }))}
      {choice("Density", c.density ?? "Comfortable", ["Comfortable", "Compact"], (density) => change({ density }))}
      {choice("Motion", c.motion ?? "System", ["System", "Reduced"], (motion) => change({ motion }))}
      <h4>Home page</h4>
      {HOME_PARTS.map(([key, label]) => (
        <Fragment key={key}>
          {choice(label, c.hidden?.includes(key) ? "Hide" : "Show", ["Show", "Hide"], (v) =>
            change({ hidden: [...(c.hidden ?? []).filter((k) => k !== key), ...(v === "Hide" ? [key] : [])] }),
          )}
        </Fragment>
      ))}
    </>
  );
}

export function ComfortButton() {
  const [c, change] = useComfort();

  return (
    <Pop
      name="Reading settings"
      label={
        <>
          <Type size={14} /> <span className="bar-word">Text</span>
        </>
      }
    >
      {() => (
        <>
          {choice("Size", c.size, Object.keys(SIZES), (size) => change({ size }))}
          {choice("Spacing", c.spacing, Object.keys(SPACING), (spacing) => change({ spacing }))}
          {choice("Page", c.paper ? "Paper" : "Dark", ["Dark", "Paper"], (v) => change({ paper: v === "Paper" }))}
          {choice("Motion", c.motion ?? "System", ["System", "Reduced"], (motion) => change({ motion }))}
        </>
      )}
    </Pop>
  );
}
