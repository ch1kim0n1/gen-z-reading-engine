// The comic library: every drawn manga page, kept and bound into volumes of
// about 180 pages that break between chapters. Older drawings of a page stay
// with it, so a redraw never loses a page.
import { createPortal } from "react-dom";
import { History, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { api, type BookManga, type MangaVolume, type ShelfPage } from "./api";
import { MangaImage } from "./Comic";

const chapters = (v: MangaVolume) =>
  v.first_chapter === v.last_chapter
    ? `Chapter ${v.first_chapter + 1}`
    : `Chapters ${v.first_chapter + 1} to ${v.last_chapter + 1}`;
const pages = (n: number) => `${n} page${n === 1 ? "" : "s"}`;

/** Loads a page only once it is near the screen: a volume can hold 180 large images. */
function Lazy({ digest, label }: { digest: string; label: string }) {
  const ref = useRef<HTMLDivElement>(null);
  const [near, setNear] = useState(false);
  useEffect(() => {
    const el = ref.current;
    if (!el || near) return;
    const io = new IntersectionObserver((e) => e.some((x) => x.isIntersecting) && setNear(true), {
      rootMargin: "1200px 0px",
    });
    io.observe(el);
    return () => io.disconnect();
  }, [near]);
  return (
    <div ref={ref} className="volume-slot">
      {near ? <MangaImage digest={digest} label={label} /> : <div className="manga-wait" />}
    </div>
  );
}

function VolumePage({ p, n, of }: { p: ShelfPage; n: number; of: number }) {
  const [old, setOld] = useState(false);
  const label = `Chapter ${p.chapter + 1}${p.title ? `, ${p.title}` : ""}, page ${p.page}`;
  return (
    <section className="volume-page">
      <Lazy digest={p.digest} label={label} />
      <div className="volume-caption">
        <span>{label}</span>
        <span className="muted">
          {n} of {of}
        </span>
      </div>
      {p.earlier.length > 0 && (
        <button className="btn volume-old" aria-expanded={old} onClick={() => setOld(!old)}>
          <History size={13} /> {old ? "Hide" : "Show"} earlier drawings ({p.earlier.length})
        </button>
      )}
      {old && (
        <div className="volume-earlier">
          {p.earlier.map((d, k) => (
            <figure key={d}>
              <Lazy digest={d} label={`${label}, earlier drawing ${k + 1}`} />
              <figcaption className="muted">
                Earlier drawing {k + 1} of {p.earlier.length}
              </figcaption>
            </figure>
          ))}
        </div>
      )}
    </section>
  );
}

function VolumeReader({ title, volume, onClose }: { title: string; volume: MangaVolume; onClose: () => void }) {
  const close = useRef<HTMLButtonElement>(null);
  // Focus moves into the reader and returns to the cover that opened it.
  useEffect(() => {
    const opener = document.activeElement as HTMLElement | null;
    close.current?.focus();
    return () => opener?.focus();
  }, []);
  useEffect(() => {
    const key = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [onClose]);
  // In the app element, not in the page: the page is its own layer.
  return createPortal(
    <div
      className="overlay volume-overlay"
      role="dialog"
      aria-modal="true"
      aria-label={`${title}, volume ${volume.number}`}
      onClick={(e) => e.target === e.currentTarget && onClose()}
      onKeyDown={(e) => {
        // Keep Tab inside the reader: wrap from the last button to the first and back.
        if (e.key !== "Tab") return;
        const all = [...e.currentTarget.querySelectorAll("button")];
        const edge = e.shiftKey ? all[0] : all[all.length - 1];
        if (document.activeElement === edge || !e.currentTarget.contains(document.activeElement)) {
          e.preventDefault();
          (e.shiftKey ? all[all.length - 1] : all[0])?.focus();
        }
      }}
    >
      <div className="volume-reader">
        <header className="volume-head">
          <div>
            <h2>
              {title}, volume {volume.number}
            </h2>
            <p className="muted">
              {chapters(volume)}, {pages(volume.pages.length)}
            </p>
          </div>
          <button ref={close} className="btn" onClick={onClose} aria-label="Close the volume">
            <X size={16} />
          </button>
        </header>
        {volume.pages.map((p, i) => (
          <VolumePage key={`${p.chapter}/${p.concept}/${p.page}`} p={p} n={i + 1} of={volume.pages.length} />
        ))}
      </div>
    </div>,
    document.querySelector(".app") ?? document.body,
  );
}

/**
 * Volume covers for one book (`bookId`, on the book's page) or for every book
 * in `titles` (the home library). Renders nothing until a page is drawn.
 */
export function MangaShelf({ bookId, titles }: { bookId?: string; titles: Record<string, string> }) {
  const [books, setBooks] = useState<BookManga[]>([]);
  const [open, setOpen] = useState<{ title: string; volume: MangaVolume } | null>(null);
  useEffect(() => void api.mangaLibrary(bookId).then(setBooks, () => {}), [bookId]);
  // Drawings of a book that was removed from the library are kept but not shown.
  const shown = books.filter((b) => titles[b.book_id] !== undefined);
  if (!shown.length) return null;
  const covers = shown.flatMap((b) =>
    b.volumes.map((v) => {
      const title = titles[b.book_id];
      return (
        <button
          key={`${b.book_id}/${v.number}`}
          className="volume-cover"
          onClick={() => setOpen({ title, volume: v })}
          aria-label={`Open ${title}, volume ${v.number}: ${chapters(v)}, ${pages(v.pages.length)}`}
        >
          <span className="volume-art">
            <MangaImage digest={v.pages[0].digest} label="" />
            <span className="volume-badge">Vol. {v.number}</span>
          </span>
          <span className="volume-meta">
            {!bookId && <strong>{title}</strong>}
            <span className="muted">
              {chapters(v)}, {pages(v.pages.length)}
            </span>
          </span>
        </button>
      );
    }),
  );
  return (
    <>
      {bookId ? (
        <>
          <div className="label">Manga</div>
          <div className="manga-shelf compact">{covers}</div>
        </>
      ) : (
        <section className="shelf-group">
          <h2 className="shelf-name">Your manga</h2>
          <div className="manga-shelf">{covers}</div>
        </section>
      )}
      {open && <VolumeReader title={open.title} volume={open.volume} onClose={() => setOpen(null)} />}
    </>
  );
}
