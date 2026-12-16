import * as ToggleGroup from "@radix-ui/react-toggle-group";
import { Type } from "lucide-react";
import { useEffect, useRef, useState } from "react";

/** Reading comfort: text size, line spacing and a warm paper theme. */
type Comfort = { size: string; spacing: string; paper: boolean };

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
}

export function ComfortButton() {
  const [open, setOpen] = useState(false);
  const [c, setC] = useState(load);
  const box = useRef<HTMLDivElement>(null);

  const change = (next: Partial<Comfort>) =>
    setC((prev) => {
      const merged = { ...prev, ...next };
      localStorage.setItem(KEY, JSON.stringify(merged));
      applyComfort(merged);
      return merged;
    });

  useEffect(() => {
    if (!open) return;
    const away = (e: PointerEvent) => box.current?.contains(e.target as Node) || setOpen(false);
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    window.addEventListener("pointerdown", away);
    window.addEventListener("keydown", esc);
    return () => {
      window.removeEventListener("pointerdown", away);
      window.removeEventListener("keydown", esc);
    };
  }, [open]);

  const group = (label: string, value: string, options: string[], set: (v: string) => void) => (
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

  return (
    <div className="comfort" ref={box}>
      <button
        className={`btn ghost ${open ? "on" : ""}`}
        aria-expanded={open}
        aria-label="Reading settings"
        onClick={() => setOpen(!open)}
      >
        <Type size={14} /> Text
      </button>
      {open && (
        <div className="comfort-pop glass" role="dialog" aria-label="Reading settings">
          {group("Size", c.size, Object.keys(SIZES), (size) => change({ size }))}
          {group("Spacing", c.spacing, Object.keys(SPACING), (spacing) => change({ spacing }))}
          {group("Theme", c.paper ? "Paper" : "Dark", ["Dark", "Paper"], (v) => change({ paper: v === "Paper" }))}
        </div>
      )}
    </div>
  );
}
