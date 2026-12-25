import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { Kit } from "./Kit";
import { Sky } from "./Sky";
import { OnboardingCard, ProfileSettings } from "./Profile";
import Guide, { guideSeen } from "./Guide";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  api,
  BOOK_GONE,
  bookHue,
  errorText,
  pageWord,
  useProgress,
  type BookCard,
  type BookFormat,
  type ChapterPlan,
  type LessonSpot,
  type Outline,
  type Settings as SettingsData,
  type ReviewQueue,
  type ModelProgress,
  type ProviderKey,
  type VoiceModel,
} from "./api";
import { Appearance, Pop, useComfort, useFocusBack } from "./Comfort";
import { listen } from "@tauri-apps/api/event";
import * as Collapsible from "@radix-ui/react-collapsible";
import * as Dialog from "@radix-ui/react-dialog";
import * as Tooltip from "@radix-ui/react-tooltip";
import BookSheet from "./BookSheet";
import Broken from "./Broken";
import Search from "./Search";
import markSvg from "./assets/brand/mark.svg?raw";
import { play, setSoundsOn, soundsOn } from "./sound";
import Across from "./Across";
import {
  Headphones,
  ArrowLeft,
  AudioLines,
  Download,
  HardDrive,
  UserRound,
  Trash2,
  Cpu,
  Cloud,
  Info,
  Laptop,
  Volume2,
  Brain,
  ChartNoAxesColumn,
  Route as RouteIcon,
  GitCompareArrows,
  DatabaseBackup,
  Puzzle,
  FolderSync,
  FolderOutput,
  Globe,
  Sparkles,
  Compass,
  BookOpen,
  Check,
  ChevronRight,
  FileText,
  History,
  Library as LibraryIcon,
  Minus,
  Orbit,
  RefreshCw,
  Settings,
  MoreHorizontal,
  ScanText,
  Search as SearchIcon,
  Square,
  SwatchBook,
  X,
  Brush,
  Package,
  type LucideIcon,
  ShieldCheck,
  LifeBuoy,
  NotebookPen,
  Pin,
  SunMoon,
} from "lucide-react";
import Notebook from "./Notebook";
import { AnimatePresence, MotionConfig, motion } from "motion/react";
import { useMotionSetting } from "./Play";
import { Galaxy } from "./Galaxy";
import { PlanetView } from "./PlanetView";
import { Constellation } from "./Charts";
import { Stats } from "./Stats";
import { Paths } from "./Paths";
import { Knowledge } from "./Knowledge";
import Audiobook from "./Audiobook";
import { GettingStarted } from "./Start";
import Help from "./Help";
import { AudioStorage, MiniPlayer } from "./Narration";
import { player } from "./player";
import { palette, themeVars, type Palette } from "./palette";
import { localVoices, saveVoicePrefs, say, voicePrefs, type VoicePrefs } from "./voice";
import { Reader } from "./Reader";
import { Recap } from "./Recap";
import { Review } from "./Review";
import { Tip } from "./Tip";
import { UpdateNotice, VersionMark, WhatsNewDialog } from "./Updates";
import { MangaSettingsPane } from "./Comic";
import { MangaShelf } from "./Manga";
import { Discover } from "./Discover";
import { OutsideSettings } from "./Outside";
import { NoteSync } from "./NoteSync";
import { PrivacySettings } from "./Privacy";
import { OlderFilesNotice } from "./OlderFiles";
import { size, StorageSettings } from "./StorageSettings";
import { Plugins } from "./Plugins";
import { BackupSettings } from "./Backup";
import { ReportSettings, studyOnScreen, useTesterClock } from "./Report";
import { StudyPage } from "./Study";
import { CopySettings } from "./Copy";
import { FindPapers, Research } from "./Research";
import { LessonView } from "./Lesson";
import { SYSTEM_KEYCHAIN, WINDOWS as IS_WINDOWS } from "./os";

const IS_MAC = navigator.userAgent.includes("Mac");
// Windows runs frameless (tauri.windows.conf.json); macOS keeps its traffic lights.

type Route =
  | { view: "library" }
  | { view: "study" }
  | { view: "review"; back?: Route }
  | { view: "stats" }
  | { view: "notebook"; back?: Route }
  | { view: "paths" }
  | { view: "knowledge" }
  | { view: "kit" }
  | { view: "galaxy"; focus?: string; restore?: boolean }
  | { view: "across" }
  | { view: "papers" }
  | { view: "discover"; topic: string; why: string }
  | { view: "research"; id: string; chapter: number }
  | { view: "book"; id: string; chapter: number }
  | { view: "map"; id: string; chapter: number; restore?: boolean }
  | { view: "planet"; id: string; chapter: number; concept: number; back: Route }
  | { view: "recap"; id: string; chapter: number }
  | { view: "audiobook"; id: string; chapter: number }
  | { view: "lesson"; id: string; chapter: number; concept: number; format?: BookFormat; readFirst?: boolean; comic?: boolean; spot?: LessonSpot; back?: Route }
  | { view: "reader"; id: string; chapter: number; concept: number | null; page?: number; find?: string; back: Route };

const PAGES = [
  ["library", "Library", LibraryIcon],
  ["paths", "Paths", RouteIcon],
  ["knowledge", "Knowledge", Brain],
  ["notebook", "Notebook", NotebookPen],
  ["stats", "Stats", ChartNoAxesColumn],
] as const;

/** What a screen reader says when a page opens. */
const PAGE_NAMES: Record<Route["view"], string> = {
  library: "Library",
  paths: "Paths",
  knowledge: "Knowledge",
  stats: "Stats",
  notebook: "Notebook",
  review: "Review",
  audiobook: "Audiobook",
  kit: "Component library",
  galaxy: "Galaxy",
  across: "Across your books",
  papers: "Find papers",
  discover: "Outside sources",
  research: "Paper",
  book: "Book",
  map: "Book map",
  planet: "Planet",
  recap: "Chapter recap",
  lesson: "Lesson",
  reader: "Book pages",
  study: "Learning study",
};

/** Views that should animate in when the route changes. A chapter switch
 * inside a book is not a new view. */
function routeKey(r: Route): string {
  switch (r.view) {
    case "lesson":
      return `lesson/${r.id}/${r.chapter}/${r.concept}/${r.readFirst ?? false}`;
    case "reader":
      return `reader/${r.id}/${r.concept}`;
    case "planet":
      return `planet/${r.id}/${r.chapter}/${r.concept}`;
    case "library":
    case "review":
    case "stats":
    case "notebook":
    case "paths":
    case "knowledge":
    case "kit":
    case "galaxy":
    case "across":
    case "papers":
    case "discover":
    case "study":
      return r.view;
    default:
      return `${r.view}/${r.id}`;
  }
}

export default function App() {
  useTesterClock();
  const reducedMotion = useMotionSetting();
  const [route, setRoute] = useState<Route>({ view: "library" });
  // The study chapter being learnt through the app's lessons, if any: a way back
  // stays on screen, and its minutes count only on the study book's own pages.
  const [studying, setStudying] = useState<{ index: number; bookId: string } | null>(null);
  useEffect(() => {
    const onBook = ["book", "map", "recap", "lesson", "reader"].includes(route.view) && "id" in route && route.id === studying?.bookId;
    studyOnScreen.lesson = studying && onBook ? studying.index : null;
  }, [studying, route]);
  const page = useRef<HTMLElement>(null);
  const [error, setError] = useState<string | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const [searching, setSearching] = useState(false);
  // The open book, so search can be scoped to it.
  const [openBook, setOpenBook] = useState<{ id: string; title: string } | null>(null);
  const openId = "id" in route ? route.id : null;
  useEffect(() => {
    if (!openId) return setOpenBook(null);
    api.books().then((b) => {
      const book = b.find((x) => x.id === openId);
      setOpenBook(book ? { id: book.id, title: book.title } : null);
    }, () => {});
  }, [openId]);
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setSearching(true);
      }
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, []);
  useEffect(() => {
    if (!note) return;
    const t = setTimeout(() => setNote(null), 5000);
    return () => clearTimeout(t);
  }, [note]);
  // null = closed; "" = opened by the user; text = opened because a request failed.
  const [settingsReason, setSettingsReason] = useState<string | null>(null);
  const [settingsTab, setSettingsTab] = useState<SettingsTab>("ai");
  // The guide opens Settings on the AI the reader picked there.
  const [settingsLocal, setSettingsLocal] = useState<boolean | null>(null);
  // Asked for from Settings; the Library also shows it on the first run.
  const [guide, setGuide] = useState(false);
  const [hue, setHue] = useState(258);
  // Inside a book, the app takes its background from the cover's main color.
  const [tint, setTint] = useState<CoverColor | null>(null);
  const bookId = "id" in route ? route.id : null;
  const previousBook = useRef<string | null>(null);
  useEffect(() => {
    let live = true;
    const start = performance.now();
    const leaving = previousBook.current !== null && previousBook.current !== bookId;
    previousBook.current = bookId;
    setTint(null);
    if (leaving) {
      requestAnimationFrame(() => {
        if (live) void api.testerVisual(false, (performance.now() - start) / 1000).catch(() => {});
      });
    }
    if (bookId) {
      coverColor(bookId).then((c) => {
        if (!live) return;
        setTint(c);
        requestAnimationFrame(() => {
          if (live) void api.testerVisual(true, (performance.now() - start) / 1000).catch(() => {});
        });
      });
    }
    return () => {
      live = false;
    };
  }, [bookId]);
  const fail = useCallback((e: unknown) => setError(errorText(e)), []);
  useEffect(() => {
    const gone = () => setError(BOOK_GONE);
    window.addEventListener("book-gone", gone);
    return () => window.removeEventListener("book-gone", gone);
  }, []);
  const resetHue = useCallback(() => setHue(258), []);

  // Provider errors are most often "not configured": open settings directly.
  const failOrSetup = useCallback((e: unknown) => {
    const text = errorText(e);
    if (/Settings|not authorized|BYOK secret|budget|API key|HTTP 40[13]/i.test(text)) {
      setSettingsTab(
        /Settings, Privacy/.test(text) ? "privacy"
        : /Settings, Storage/.test(text) ? "storage"
        : /manga|image budget|OpenAI key|Codex/i.test(text) ? "manga"
        : /Voice and sound/.test(text) ? "voice"
        : /Settings, Models/.test(text) ? "models"
        : "ai",
      );
      setSettingsReason(text);
    } else {
      setError(text);
    }
  }, []);

  // The player comes back where it was when the app closed.
  useEffect(() => {
    player.onFail(fail);
    api.lastNarration().then((n) => n && player.load(n), () => {});
  }, [fail]);

  return (
    <MotionConfig reducedMotion={reducedMotion}>
    <Tooltip.Provider delayDuration={300}>
    <div
      className={`app ${IS_MAC ? "mac" : ""} ${tint ? "cover-tint" : ""} ${tint?.pal.light ? "on-light" : ""}`}
      style={{ "--hue": tint?.hue ?? hue, ...(tint && themeVars(tint.pal)) } as CSSProperties}
    >
      <a className="skip-link" href="#main-content">Skip to main content</a>
      <div className="cosmos" aria-hidden>
        <Sky />
      </div>
      <header className="topbar" data-tauri-drag-region>
        {route.view !== "library" && (
          <button
            className="btn ghost icon-btn"
            aria-label="Back"
            onClick={() =>
              setRoute(
                "back" in route && route.back
                  ? route.back
                  : route.view === "lesson" || route.view === "map" || route.view === "recap" || route.view === "research" || route.view === "audiobook"
                    ? { view: "book", id: route.id, chapter: route.chapter }
                    : { view: route.view === "discover" ? "knowledge" : "library" },
              )
            }
          >
            <ArrowLeft size={17} />
          </button>
        )}
        <button className="brand btn ghost" aria-label="Reading Engine, library" onClick={() => setRoute({ view: "library" })}>
          <span className="brand-mark" aria-hidden dangerouslySetInnerHTML={{ __html: markSvg }} />
          <span className="nav-label">Reading Engine</span>
        </button>
        <div className="spacer" data-tauri-drag-region />
        <nav className="topnav" aria-label="Main">
          <UpdateNotice fail={fail} />
          <button className="btn ghost" aria-label="Search (Ctrl+K)" onClick={() => setSearching(true)}>
            <SearchIcon size={15} />
            <span className="nav-label">Search</span>
          </button>
          {PAGES.map(([view, name, Icon]) => (
            <button
              key={view}
              className={`btn ghost ${route.view === view ? "on" : ""}`}
              aria-current={route.view === view ? "page" : undefined}
              aria-label={name}
              onClick={() => setRoute({ view })}
            >
              <Icon size={15} />
              <span className="nav-label">{name}</span>
            </button>
          ))}
          <button className="btn ghost" aria-label="Settings" onClick={() => setSettingsReason("")}>
            <Settings size={15} />
            <span className="nav-label">Settings</span>
          </button>
        </nav>
        {IS_WINDOWS && <WindowControls />}
      </header>

      <main
        ref={page}
        id="main-content"
        tabIndex={-1}
        aria-label={PAGE_NAMES[route.view]}
        className="scroll"
        style={{ overflow: route.view === "library" ? "auto" : "hidden" }}
      >
        <AnimatePresence
          mode="wait"
          initial={false}
          // The button that opened the page went with the old one. Without this
          // a keyboard starts again at the top and a screen reader says nothing.
          onExitComplete={() => setTimeout(() => document.activeElement === document.body && page.current?.focus({ preventScroll: true }))}
        >
          <motion.div
            key={routeKey(route)}
            className="route"
            initial={{ opacity: 0, y: 8 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -4 }}
            transition={{ duration: 0.18, ease: [0.22, 1, 0.36, 1] }}
          >
            <Broken>
            {route.view === "library" && (
              <Library
                onReview={() => setRoute({ view: "review" })}
                onGalaxy={() => setRoute({ view: "galaxy" })}
                onAcross={() => setRoute({ view: "across" })}
                onPapers={() => setRoute({ view: "papers" })}
                onOpen={(book) => {
                  setHue(bookHue(book.title));
                  setRoute({ view: "book", id: book.id, chapter: 0 });
                }}
                onHue={resetHue}
                onProfile={() => (setSettingsTab("you"), setSettingsReason(""))}
                guide={guide}
                onGuideDone={() => setGuide(false)}
                onSetUpAi={(local) => (setSettingsLocal(local), setSettingsTab("ai"), setSettingsReason(""))}
                onResume={(c) => {
                  api.note("return");
                  touchBook(c.book_id);
                  setHue(bookHue(c.title));
                  setRoute({ view: "lesson", id: c.book_id, chapter: c.chapter, concept: c.concept, format: c.format });
                }}
                notify={setNote}
                fail={failOrSetup}
              />
            )}
            {route.view === "book" && (
              <BookView
                key={route.id}
                id={route.id}
                chapter={route.chapter}
                onHue={setHue}
                onChapter={(chapter) => setRoute({ ...route, chapter })}
                onLesson={(concept, format, comic) =>
                  setRoute({ view: "lesson", id: route.id, chapter: route.chapter, concept, format, comic })
                }
                onRead={(concept) =>
                  setRoute({ view: "reader", id: route.id, chapter: route.chapter, concept, back: route })
                }
                onMap={() => setRoute({ ...route, view: "map" })}
                onListen={() => setRoute({ ...route, view: "audiobook" })}
                onRecap={() => setRoute({ ...route, view: "recap" })}
                onResearch={() => setRoute({ ...route, view: "research" })}
                fail={failOrSetup}
              />
            )}
            {(route.view === "map" || route.view === "galaxy") && (
              <Galaxy
                focus={route.view === "map" ? route.id : route.focus}
                restore={route.restore}
                onExplore={(id, title, chapter, concept) => {
                  touchBook(id);
                  setHue(bookHue(title));
                  setRoute({ view: "planet", id, chapter, concept, back: { ...route, restore: true } });
                }}
                onLesson={(id, chapter, concept) => setRoute({ view: "lesson", id, chapter, concept })}
                fail={failOrSetup}
              />
            )}
            {route.view === "planet" && (
              <PlanetView
                key={`${route.id}/${route.chapter}/${route.concept}`}
                bookId={route.id}
                chapter={route.chapter}
                concept={route.concept}
                onBack={() => setRoute(route.back)}
                onLesson={(to) => {
                  touchBook(to.id);
                  setRoute({ view: "lesson", ...to, back: route });
                }}
                onRead={(page, find) =>
                  setRoute({ view: "reader", id: route.id, chapter: route.chapter, concept: page === undefined ? route.concept : null, page, find, back: route })
                }
                onReview={() => setRoute({ view: "review", back: route })}
                onNotebook={() => setRoute({ view: "notebook", back: route })}
                onTravel={(c) => {
                  touchBook(c.book_id);
                  setHue(bookHue(c.book_title));
                  setRoute({ view: "planet", id: c.book_id, chapter: c.chapter, concept: c.concept, back: route });
                }}
              />
            )}
            {route.view === "study" && (
              <StudyPage
                onLesson={(id, chapter, index) => (setStudying({ index, bookId: id }), touchBook(id), setRoute({ view: "book", id, chapter }))}
                onLearning={(bookId, index) =>
                  // Keeps the same object when nothing changed, so the page does not loop.
                  setStudying((old) => (index === null ? null : old?.index === index && old.bookId === bookId ? old : { index, bookId }))
                }
                onEnd={() => setStudying(null)}
              />
            )}
            {route.view === "audiobook" && <Audiobook key={route.id} bookId={route.id} fail={failOrSetup} />}
            {route.view === "recap" && <Recap bookId={route.id} chapter={route.chapter} fail={failOrSetup} />}
            {route.view === "lesson" && (
              <LessonView
                key={`${route.id}/${route.chapter}/${route.concept}`}
                bookId={route.id}
                format={route.format}
                chapter={route.chapter}
                concept={route.concept}
                onNext={(concept) => setRoute({ ...route, concept, comic: false, spot: undefined, back: undefined })}
                onBack={() => setRoute({ view: "book", id: route.id, chapter: route.chapter })}
                readFirst={route.readFirst}
                comic={route.comic}
                spot={route.spot}
                onPlanet={() =>
                  setRoute({ view: "planet", id: route.id, chapter: route.chapter, concept: route.concept, back: { ...route, comic: false, spot: undefined } })
                }
                onFullLesson={() => setRoute({ ...route, readFirst: false })}
                onRead={() => setRoute({ ...route, view: "reader", back: { ...route, comic: false, spot: undefined } })}
                fail={failOrSetup}
              />
            )}
            {route.view === "discover" && (
              <Discover
                topic={route.topic}
                why={route.why}
                onAdd={(id, title) =>
                  api.importPaper(id).then((book) => {
                    touchBook(book);
                    setHue(bookHue(title));
                    setRoute({ view: "research", id: book, chapter: 0 });
                  }, fail)
                }
                fail={failOrSetup}
              />
            )}
            {route.view === "papers" && (
              <FindPapers
                onOpen={(id, title) => {
                  touchBook(id);
                  setHue(bookHue(title));
                  setRoute({ view: "research", id, chapter: 0 });
                }}
                fail={fail}
              />
            )}
            {route.view === "research" && (
              <Research
                bookId={route.id}
                onSource={(page, find) =>
                  setRoute({ view: "reader", id: route.id, chapter: route.chapter, concept: null, page, find, back: route })
                }
                fail={failOrSetup}
              />
            )}
            {route.view === "across" && (
              <Across
                onLibrary={() => setRoute({ view: "library" })}
                fail={failOrSetup}
                onRead={(id, title, page) => {
                  touchBook(id);
                  setHue(bookHue(title));
                  setRoute({ view: "reader", id, chapter: 0, concept: null, page, back: route });
                }}
              />
            )}
            {route.view === "paths" && (
              <Paths
                onLibrary={() => setRoute({ view: "library" })}
                onOpen={(s) => {
                  touchBook(s.book_id);
                  setHue(bookHue(s.book_title));
                  setRoute({ view: "lesson", id: s.book_id, chapter: s.chapter, concept: s.index });
                }}
                onHue={resetHue}
                fail={fail}
                failOrSetup={failOrSetup}
              />
            )}
            {route.view === "kit" && <Kit />}
            {route.view === "knowledge" && (
              <Knowledge
                onLibrary={() => setRoute({ view: "library" })}
                onOpen={(c) => {
                  touchBook(c.book_id);
                  setHue(bookHue(c.book_title));
                  setRoute({ view: "lesson", id: c.book_id, chapter: c.chapter, concept: c.index });
                }}
                onReview={() => setRoute({ view: "review" })}
                onProfile={() => (setSettingsTab("you"), setSettingsReason(""))}
                onDiscover={(topic, why) => setRoute({ view: "discover", topic, why })}
                fail={fail}
              />
            )}
            {route.view === "notebook" && (
              <Notebook
                fail={fail}
                onOpen={(id, title, page, find) => {
                  touchBook(id);
                  setHue(bookHue(title));
                  setRoute({ view: "reader", id, chapter: 0, concept: null, page, find: find || undefined, back: route });
                }}
              />
            )}
            {route.view === "stats" && (
              <Stats
                onLibrary={() => setRoute({ view: "library" })}
                onBook={(id, title) => {
                  touchBook(id);
                  setHue(bookHue(title));
                  setRoute({ view: "book", id, chapter: 0 });
                }}
                fail={fail}
              />
            )}
            {route.view === "review" && <Review onDone={() => setRoute(route.back ?? { view: "library" })} fail={fail} />}
            {route.view === "reader" && (
              <Reader
                key={`${route.id}/${route.chapter}/${route.concept}`}
                bookId={route.id}
                chapter={route.chapter}
                concept={route.concept}
                at={route.page}
                find={route.find}
                onFullBook={(chapter, page) => setRoute({ ...route, chapter, concept: null, page })}
                onLesson={(chapter, concept) => setRoute({ view: "lesson", id: route.id, chapter, concept })}
                onStartLesson={
                  // Read first: from the chapter map, finishing the pages starts the
                  // after-reading lesson. From a lesson, Back returns to it.
                  route.concept !== null && route.back.view === "book"
                    ? () =>
                        setRoute({
                          view: "lesson",
                          id: route.id,
                          chapter: route.chapter,
                          concept: route.concept!,
                          readFirst: true,
                        })
                    : undefined
                }
                fail={fail}
              />
            )}
            </Broken>
          </motion.div>
        </AnimatePresence>
      </main>
      <VersionMark />
      <WhatsNewDialog />
      {studying !== null && route.view !== "study" && (
        <button className="btn primary study-back" onClick={() => setRoute({ view: "study" })}>
          Back to the study
        </button>
      )}
      <MiniPlayer
        onOpen={(n) => {
          touchBook(n.book_id);
          setHue(bookHue(n.book_title));
          setRoute(
            n.book
              ? { view: "audiobook", id: n.book_id, chapter: n.chapter }
              : { view: "lesson", id: n.book_id, chapter: n.chapter, concept: n.concept, readFirst: n.read_first },
          );
        }}
      />

      <OlderFilesNotice onCopy={() => (setSettingsTab("copy"), setSettingsReason(""))} fail={fail} />
      {settingsReason !== null && (
        <SettingsModal
          reason={settingsReason}
          start={settingsTab}
          startLocal={settingsLocal}
          onGuide={() => (setSettingsReason(null), setSettingsTab("ai"), setSettingsLocal(null), setRoute({ view: "library" }), setGuide(true))}
          onClose={() => (setSettingsReason(null), setSettingsTab("ai"), setSettingsLocal(null), window.dispatchEvent(new Event("settings-closed")))}
          onKit={() => (setSettingsReason(null), setSettingsTab("ai"), setSettingsLocal(null), setRoute({ view: "kit" }))}
          onStudy={() => (setSettingsReason(null), setSettingsTab("ai"), setSettingsLocal(null), setRoute({ view: "study" }))}
          fail={fail}
        />
      )}
      {searching && (
        <Search
          commands={[
            ...PAGES.map(([view, name]) => ({ name, run: () => (setSearching(false), setRoute({ view })) })),
            { name: "Find a paper", run: () => (setSearching(false), setRoute({ view: "papers" })) },
            { name: "Across books", run: () => (setSearching(false), setRoute({ view: "across" })) },
            { name: "Settings", run: () => (setSearching(false), setSettingsTab("ai"), setSettingsReason("")) },
          ]}
          book={openBook}
          onClose={() => setSearching(false)}
          onLesson={(id, title, chapter, concept, readFirst) => {
            setSearching(false);
            touchBook(id);
            setHue(bookHue(title));
            setRoute({ view: "lesson", id, chapter, concept, readFirst });
          }}
          onOpen={(id, title, page, find) => {
            setSearching(false);
            touchBook(id);
            setHue(bookHue(title));
            setRoute({ view: "reader", id, chapter: 0, concept: null, page, find, back: route });
          }}
        />
      )}
      {note && !error && (
        <div className="toast info" role="status">
          <span>{note}</span>
          <button aria-label="Dismiss" onClick={() => setNote(null)}>
            ×
          </button>
        </div>
      )}
      {error && (
        <div className="toast" role="alert">
          <span>{error}</span>
          <button aria-label="Dismiss" onClick={() => setError(null)}>
            ×
          </button>
        </div>
      )}
    </div>
    </Tooltip.Provider>
    </MotionConfig>
  );
}

function WindowControls() {
  const win = getCurrentWindow();
  return (
    <div className="window-controls">
      <button aria-label="Minimize" onClick={() => win.minimize()}>
        <Minus size={13} strokeWidth={1.5} />
      </button>
      <button aria-label="Maximize" onClick={() => win.toggleMaximize()}>
        <Square size={11} strokeWidth={1.5} />
      </button>
      <button aria-label="Close" className="close" onClick={() => win.close()}>
        <X size={13} strokeWidth={1.5} />
      </button>
    </div>
  );
}

// ---------------------------------------------------------------- library

// One request per book per session; null when the book has no cover.
const covers = new Map<string, Promise<string | null>>();
const coverUrl = (bookId: string) => {
  let hit = covers.get(bookId);
  if (!hit) {
    hit = api.bookCover(bookId).catch(() => null);
    covers.set(bookId, hit);
  }
  return hit;
};

/** Covers are cleared in Storage, and when older files are encrypted. Then the app makes the cover again. */
const coverAgain = (bookId: string) => {
  const hit = api.bookCover(bookId).then((u) => `${u}?${Date.now()}`, () => null);
  covers.set(bookId, hit);
  return hit;
};

/**
 * From the cover's main color (the most common one after coarse quantizing,
 * averaged over its pixels): its hue, and the softened reading palette.
 */
type CoverColor = { hue: number; pal: Palette };
const colors = new Map<string, Promise<CoverColor | null>>();
/** The hue of a book's cover, for its galaxy; null without a cover. */
export const coverHue = (bookId: string) => coverColor(bookId).then((c) => c?.hue ?? null);
export const coverColor = (bookId: string) => {
  let hit = colors.get(bookId);
  if (!hit) {
    hit = coverUrl(bookId).then(async (url) => {
      if (!url) return null;
      const found = await mainColor(url);
      const again = found ? null : await coverAgain(bookId);
      return again ? mainColor(again) : found;
    });
    colors.set(bookId, hit);
  }
  return hit;
};
async function mainColor(url: string): Promise<CoverColor | null> {
  const img = new Image();
  // Without this the canvas can't be read: the cover has another address than the page.
  img.crossOrigin = "anonymous";
  img.src = url;
  await img.decode().catch(() => null);
  if (!img.naturalWidth) return null;
  const [w, h] = [40, 60];
  const ctx = Object.assign(document.createElement("canvas"), { width: w, height: h }).getContext("2d");
  if (!ctx) return null;
  // WebKit sometimes draws nothing right after decode() resolves, so draw again until something is there.
  let px = new Uint8ClampedArray();
  for (let tries = 0; tries < 20 && !px.some(Boolean); tries++) {
    if (tries) await new Promise((r) => setTimeout(r, 50));
    ctx.drawImage(img, 0, 0, w, h);
    px = ctx.getImageData(0, 0, w, h).data;
  }
  if (!px.some(Boolean)) return null;
  const buckets = new Map<number, [number, number, number, number]>();
  for (let i = 0; i < px.length; i += 4) {
    const [r, g, b] = [px[i], px[i + 1], px[i + 2]];
    const key = ((r >> 5) << 6) | ((g >> 5) << 3) | (b >> 5);
    const s = buckets.get(key) ?? [0, 0, 0, 0];
    buckets.set(key, [s[0] + r, s[1] + g, s[2] + b, s[3] + 1]);
  }
  const [r, g, b, n] = [...buckets.values()].reduce((a, c) => (c[3] > a[3] ? c : a));
  const rgb: [number, number, number] = [Math.round(r / n), Math.round(g / n), Math.round(b / n)];
  const [max, min] = [Math.max(...rgb), Math.min(...rgb)];
  const hue =
    max === min
      ? 220
      : Math.round(
          (max === rgb[0]
            ? ((rgb[1] - rgb[2]) / (max - min) + 6) % 6
            : max === rgb[1]
              ? (rgb[2] - rgb[0]) / (max - min) + 2
              : (rgb[0] - rgb[1]) / (max - min) + 4) * 60,
        );
  return { hue, pal: palette(rgb) };
}

/** A panel in one book's own colors, on a page that is outside the book (VD01). */
export function BookWorld({ bookId, className = "", children }: { bookId: string; className?: string; children: ReactNode }) {
  const [tint, setTint] = useState<CoverColor | null | undefined>(undefined);
  useEffect(() => {
    let live = true;
    coverColor(bookId).then((c) => live && setTint(c), () => live && setTint(null));
    return () => {
      live = false;
    };
  }, [bookId]);
  // The colors come first, so the panel never shows in one color and changes to another.
  const style = tint === undefined ? { visibility: "hidden" } : tint ? themeVars(tint.pal) : undefined;
  return (
    <div className={`${className} ${tint ? "book-world" : ""} ${tint?.pal.light ? "on-light" : ""}`} style={style as CSSProperties}>
      {children}
    </div>
  );
}

/** The book's real cover when it has one, else a generated one with its title. */
export function Cover({ bookId, title, author, style }: { bookId?: string; title: string; author?: string; style?: CSSProperties }) {
  const [url, setUrl] = useState<string | null>(null);
  const retried = useRef(false);
  useEffect(() => {
    let live = true;
    retried.current = false;
    if (bookId) coverUrl(bookId).then((u) => live && setUrl(u));
    return () => {
      live = false;
    };
  }, [bookId]);
  return (
    <div className={`cover ${url ? "real" : ""}`} style={{ "--h": bookHue(title), ...style } as CSSProperties}>
      {url ? (
        <img
          src={url}
          alt={`Cover of ${title}`}
          draggable={false}
          onError={() => {
            setUrl(null);
            if (!bookId || retried.current) return;
            retried.current = true;
            void coverAgain(bookId).then(setUrl);
          }}
        />
      ) : (
        <>
          <div className="cover-title">{title}</div>
          {author && <div className="cover-author">{author}</div>}
        </>
      )}
    </div>
  );
}

function Library({
  onOpen,
  onReview,
  onGalaxy,
  onAcross,
  onPapers,
  onHue,
  onProfile,
  onResume,
  notify,
  fail,
  guide,
  onGuideDone,
  onSetUpAi,
}: {
  guide: boolean;
  onGuideDone: () => void;
  onSetUpAi: (local: boolean) => void;
  onProfile: () => void;
  onResume: (c: ContinueItem) => void;
  onOpen: (b: BookCard) => void;
  onReview: () => void;
  onGalaxy: () => void;
  onAcross: () => void;
  onPapers: () => void;
  onHue: () => void;
  notify: (text: string) => void;
  fail: (e: unknown) => void;
}) {
  const [books, setBooks] = useState<BookCard[] | null>(null);
  const [importing, setImporting] = useState(false);
  const [review, setReview] = useState<ReviewQueue | null>(null);
  const [all, setAll] = useState(false);
  const [managing, setManaging] = useState<BookCard | null>(null);
  const [picked, setFilter] = useState<string | null>(null);
  const [pins, setPins] = useState(pinnedIds);
  const [{ hidden = [] }] = useComfort();
  const pin = (id: string) => {
    const next = pins.includes(id) ? pins.filter((x) => x !== id) : [...pins, id];
    localStorage.setItem(PINNED, JSON.stringify(next));
    setPins(next);
  };
  const [seen, setSeen] = useState(guideSeen);

  useEffect(() => {
    onHue();
    api.books().then(setBooks, fail);
    api.reviewDue().then(setReview, () => {});
    const changed = () => {
      api.books().then(setBooks, fail);
      api.reviewDue().then(setReview, () => {});
    };
    window.addEventListener("library-changed", changed);
    return () => window.removeEventListener("library-changed", changed);
  }, [onHue, fail]);

  // Scanned books read their pages in the background: refresh until they finish.
  const scanning = books?.filter((b) => b.scanning) ?? [];
  useEffect(() => {
    if (!scanning.length) return;
    const t = setTimeout(() => api.books().then(setBooks, () => {}), 2000);
    return () => clearTimeout(t);
  }, [books]); // eslint-disable-line react-hooks/exhaustive-deps

  const add = async (): Promise<boolean> => {
    if (!(await api.pickBook())) return false;
    setImporting(true);
    try {
      const book = await api.importBook();
      touchBook(book.id);
      if (book.duplicate) notify(`${book.title} was already in your library. It is still one book, and its file is in place.`);
      else play("ready");
      if (book.scanning) api.books().then(setBooks, fail);
      else onOpen(book);
      return true;
    } catch (e) {
      fail(e);
      api.books().then(setBooks, fail);
      return false;
    } finally {
      setImporting(false);
    }
  };

  if (books === null) return null;
  const openBook = (b: BookCard) => {
    if (b.scanning) return;
    touchBook(b.id);
    onOpen(b);
  };
  // Collections, then tags (marked "#").
  const labels: [string, string][] = [
    ...[...new Set(books.flatMap((b) => b.collections))].sort().map((n): [string, string] => ["", n]),
    ...[...new Set(books.flatMap((b) => b.tags))].sort().map((n): [string, string] => ["#", n]),
  ];
  // A label can go while it filters the shelf (its last book left it); then show every book.
  const filter = labels.some(([kind, name]) => kind + name === picked) ? picked : null;
  // Pinned first, then last opened, then books with progress; the rest keep the library's order.
  const order = recentIds();
  const rank = (b: BookCard) => (order.indexOf(b.id) + 1 || order.length + 1);
  const matching = books
    .filter((b) => filter === null || (filter.startsWith("#") ? b.tags.includes(filter.slice(1)) : b.collections.includes(filter)))
    .sort((a, b) => Number(pins.includes(b.id)) - Number(pins.includes(a.id)) || rank(a) - rank(b) || Number(b.passed > 0) - Number(a.passed > 0));
  const shown = all ? matching : matching.slice(0, FIRST);
  const sheet = managing && (
    <BookSheet
      book={managing}
      fail={fail}
      onOpenEdition={(id) => {
        const e = books.find((b) => b.id === id);
        setManaging(null);
        if (e) openBook(e);
      }}
      onClose={(changed) => {
        setManaging(null);
        if (changed) api.books().then(setBooks, fail);
      }}
    />
  );
  // Someone with books already, or who closed it once, only gets the guide by asking for it.
  const tour = (guide || (!seen && books.length === 0)) && (
    <Guide onSettings={onSetUpAi} onAdd={add} onClose={() => (setSeen(true), onGuideDone())} />
  );
  // With the guide open it stays mounted, so a failed import returns to its step.
  if (importing && !tour) {
    return (
      <Thinking title="Opening your book…" tip="Reading the pages and finding the chapters." />
    );
  }
  if (books.length === 0) {
    return (
      <div className="page">
        <div className="empty glass">
          <div className="icon" aria-hidden>
            <LibraryIcon size={36} />
          </div>
          <h2>Your library is a blank universe <Help of="library" /></h2>
          <p>
            Add a nonfiction book as a PDF or EPUB. We'll find its chapters, break them into
            concepts, and teach each one as an interactive lesson, every quote linked back to the
            page.
          </p>
          <button className="btn primary" onClick={add}>
            + Add a book
          </button>
        </div>
        <GettingStarted books={books.length} onSetUpAi={() => onSetUpAi(false)} onAdd={add} />
        {tour}
      </div>
    );
  }
  return (
    <div className="page">
      <div className="hero hero-row">
        <h1>Your library <Help of="library" /></h1>
        <div className="hero-actions">
          <Pop
            name="Explore library"
            label={
              <>
                <Sparkles size={14} /> Explore
              </>
            }
          >
            {(close) => (
              <div className="menu">
                <button onClick={() => (close(), onGalaxy())}>
                  <Sparkles size={14} /> Book galaxy
                </button>
                <button onClick={() => (close(), onAcross())}>
                  <GitCompareArrows size={14} /> Across books
                </button>
                <button onClick={() => (close(), onPapers())}>
                  <FileText size={14} /> Find a paper
                </button>
              </div>
            )}
          </Pop>
          <button className="btn primary" onClick={add}>
            + Add a book <span className="add-sub-inline">PDF or EPUB</span>
          </button>
        </div>
      </div>
      <OnboardingCard onSetUp={onProfile} />
      {/* Loads again when a book is added or removed. */}
      {!hidden.includes("continue") && <ContinueLearning key={books.map((b) => b.id).join()} onResume={onResume} />}
      {!hidden.includes("review") && review && review.due > 0 && (
        <button className="review-card glass" onClick={onReview}>
          <span className="review-icon" aria-hidden>
            <History size={20} />
          </span>
          <span>
            <strong>
              {review.due} question{review.due === 1 ? "" : "s"} to review
            </strong>
            <span className="muted">Ones you missed earlier, back at the right time so they stick.</span>
          </span>
          <ChevronRight size={18} />
        </button>
      )}
      <GettingStarted books={books.length} onSetUpAi={() => onSetUpAi(false)} onAdd={add} />
      {scanning.map((b) => (
        <div key={b.id} className="review-card glass scanning" role="status">
          <span className="review-icon" aria-hidden>
            <ScanText size={20} />
          </span>
          <span>
            <strong>Reading the scanned pages of {b.title}</strong>
            <span className="muted">
              Page {b.scanning![0]} of {b.scanning![1]}. Text recognition runs on this computer, and
              the book opens when it's done.
            </span>
            <span className="cover-progress" aria-hidden>
              <span style={{ width: `${(b.scanning![0] / b.scanning![1]) * 100}%` }} />
            </span>
          </span>
        </div>
      ))}
      <section className="shelf-group" aria-labelledby="your-books">
        <div className="shelf-head">
          <h2 className="shelf-name" id="your-books">
            Your books
          </h2>
          {labels.length > 0 && (
            <div className="chips shelf-filter" role="group" aria-label="Show books in">
              <button className={`chip${filter === null ? " on" : ""}`} aria-pressed={filter === null} onClick={() => setFilter(null)}>
                All
              </button>
              {labels.map(([kind, name]) => (
                <button
                  key={kind + name}
                  className={`chip${kind === "#" ? " tag" : ""}${filter === kind + name ? " on" : ""}`}
                  aria-pressed={filter === kind + name}
                  onClick={() => setFilter(filter === kind + name ? null : kind + name)}
                >
                  {kind === "#" ? `#${name}` : name}
                </button>
              ))}
            </div>
          )}
        </div>
        <div className="shelf">
          {shown.map((b) => (
            <BookTile key={b.id} book={b} onOpen={openBook} onManage={setManaging} pinned={pins.includes(b.id)} onPin={() => pin(b.id)} />
          ))}
        </div>
        {shown.length < matching.length && (
          <button className="btn shelf-more" onClick={() => setAll(true)}>
            Show all {matching.length} books
          </button>
        )}
      </section>
      {!hidden.includes("comics") && <MangaShelf titles={Object.fromEntries(books.map((b) => [b.id, b.title]))} />}
      {sheet}
      {tour}
    </div>
  );
}

/** Two full rows at the default window size. Every cover is read from disk, so a large library waits for "Show all". */
const FIRST = 12;

type ContinueItem = Awaited<ReturnType<typeof api.continueLearning>>[number];

/**
 * The lessons in progress, newest first. The newest is a doorway: a panel in
 * its book's own colors (VD01), with the cover and one way back in.
 */
function ContinueLearning({ onResume }: { onResume: (c: ContinueItem) => void }) {
  const [items, setItems] = useState<ContinueItem[]>([]);
  useEffect(() => {
    let live = true;
    api.continueLearning().then((found) => live && setItems(found), () => {});
    return () => {
      live = false;
    };
  }, []);
  if (!items.length) return null;
  const [first, ...rest] = items;
  return (
    <section className={`resume ${rest.length ? "" : "alone"}`} aria-label="Continue reading">
      <BookWorld bookId={first.book_id} className="resume-main">
        <Cover bookId={first.book_id} title={first.title} />
        <div className="resume-text">
          <p className="resume-book">{first.title}</p>
          <h2>{first.concept_title}</h2>
          {first.chapter_title && <p className="resume-chapter">{first.chapter_title}</p>}
          <ConceptLine done={first.done} total={first.total} seed={first.book_id} />
          <button className="btn primary" onClick={() => onResume(first)}>
            Continue reading
          </button>
        </div>
      </BookWorld>
      {rest.length > 0 && (
        <div className="resume-rest">
          {rest.map((c) => (
            <button key={c.book_id} className="continue-card" onClick={() => onResume(c)}>
              <Cover bookId={c.book_id} title={c.title} />
              <span className="continue-text">
                <span className="muted">{c.title}</span>
                <strong>{c.concept_title}</strong>
                <span className="muted">
                  {c.done} of {c.total} concepts read
                </span>
              </span>
            </button>
          ))}
        </div>
      )}
    </section>
  );
}

/** How much of a chapter is read: one node per concept, filled once read. */
function ConceptLine({ done, total, seed }: { done: number; total: number; seed: string }) {
  return (
    <div className="concept-line">
      <Constellation filled={Array.from({ length: total }, (_, i) => i < done)} seed={seed} />
      <span>
        {done} of {total} concepts read
      </span>
    </div>
  );
}

// The order books were last opened, newest first, so "Your books" leads with them.
// ponytail: kept in localStorage per device; move to storage when accounts arrive.
const RECENT = "recentBooks";
const recentIds = (): string[] => JSON.parse(localStorage.getItem(RECENT) ?? "[]");
const touchBook = (id: string) =>
  localStorage.setItem(RECENT, JSON.stringify([id, ...recentIds().filter((x) => x !== id)].slice(0, 50)));

// Books the reader keeps first on the shelf.
const PINNED = "pinnedBooks";
const pinnedIds = (): string[] => JSON.parse(localStorage.getItem(PINNED) ?? "[]");

function BookTile({
  book: b,
  onOpen,
  onManage,
  pinned,
  onPin,
}: {
  book: BookCard;
  pinned: boolean;
  onPin: () => void;
  onOpen: (b: BookCard) => void;
  onManage: (b: BookCard) => void;
}) {
  return (
    <div className="book-tile">
      <button className="book" onClick={() => onOpen(b)}>
        <Cover bookId={b.id} title={b.title} author={b.creators[0]} />
        <div className="book-name">{b.title}</div>
        <div className="book-meta">
          {[b.creators[0], b.editions > 0 && `${b.editions + 1} editions`, b.source_removed && "no original file"].filter(Boolean).join(", ")}
        </div>
        {b.passed > 0 && (
          <div
            className="cover-progress"
            role="progressbar"
            aria-label={`${Math.round(b.progress * 100)}% complete`}
            aria-valuenow={Math.round(b.progress * 100)}
          >
            <div style={{ width: `${b.progress * 100}%` }} />
          </div>
        )}
        <div className="book-count">
          {b.passed > 0
            ? `${b.passed} of ${b.estimated ? "about " : ""}${b.concepts} completed`
            : b.format === "epub"
              ? "EPUB"
              : `${b.pages} pages`}
        </div>
      </button>
      <button className={`btn icon-btn book-pin${pinned ? " on" : ""}`} aria-label={`Pin ${b.title} to the top`} aria-pressed={pinned} onClick={onPin}>
        <Pin size={14} />
      </button>
      <button className="btn icon-btn book-more" aria-label={`Organize or remove ${b.title}`} onClick={() => onManage(b)}>
        <MoreHorizontal size={15} />
      </button>
    </div>
  );
}

// ---------------------------------------------------------------- book

export function Thinking({ title, tip, onCancel }: { title: string; tip: string; onCancel?: () => void }) {
  return (
    <div className="thinking" role="status" aria-live="polite">
      <div className="orbit" aria-hidden>
        <span className="brand-mark" dangerouslySetInnerHTML={{ __html: markSvg }} />
        <i />
      </div>
      <h3>{title}</h3>
      <p className="thinking-tip">{tip}</p>
      {onCancel && (
        <button className="btn" onClick={onCancel}>
          Cancel
        </button>
      )}
    </div>
  );
}

/** Concept orb colours, matching .concept.done / .pending in styles.css. */
const ORB: Record<string, string> = {
  done: "var(--good-wash)",
  pending: "var(--accent-wash)",
  "": "var(--bg)",
};

function BookView({
  id,
  chapter,
  onHue,
  onChapter,
  onLesson,
  onRead,
  onMap,
  onListen,
  onRecap,
  onResearch,
  fail,
}: {
  id: string;
  chapter: number;
  onMap: () => void;
  onListen: () => void;
  onRecap: () => void;
  onResearch: () => void;
  onHue: (h: number) => void;
  onChapter: (c: number) => void;
  onLesson: (concept: number, format: BookFormat, comic?: boolean) => void;
  /** Manual reading: a concept's pages, or null for the whole book. */
  onRead: (concept: number | null) => void;
  fail: (e: unknown) => void;
}) {
  const [outline, setOutline] = useState<Outline | null>(null);
  const [plan, setPlan] = useState<ChapterPlan | null>(null);
  const [mapping, setMapping] = useState(false);
  const [isPaper, setIsPaper] = useState(false);
  const [progress, updateProgress] = useProgress(id);
  // Cancel just stops waiting: a finished map is still saved for next time.
  const attempt = useRef(0);
  const opened = useRef(false);

  useEffect(() => {
    api.outline(id).then((o) => {
      setOutline(o);
      onHue(bookHue(o.title));
    }, fail);
    api.paper(id).then((p) => setIsPaper(!!p), fail);
  }, [id, onHue, fail]);

  // On opening a book: go back to where the learner left off, else skip the
  // title page and copyright to the first real chapter.
  useEffect(() => {
    if (!outline || !progress || opened.current) return;
    opened.current = true;
    if (chapter !== 0) return;
    const last = progress.last?.chapter;
    const first = outline.chapters.find((c) => c.teachable)?.index;
    const target = last !== undefined && outline.chapters[last] ? last : first;
    if (target !== undefined && target !== chapter) onChapter(target);
  }, [outline, progress, chapter, onChapter]);

  // Complete (green) = quizzes passed; read but not passed = yellow, work left.
  const isDone = (k: number) => progress?.passed.includes(`${chapter}/${k}`) ?? false;
  const isRead = (k: number) => progress?.done.includes(`${chapter}/${k}`) ?? false;
  const doneIn = (c: number) => progress?.passed.filter((d) => d.startsWith(`${c}/`)).length ?? 0;
  const readIn = (c: number) => progress?.done.filter((d) => d.startsWith(`${c}/`)).length ?? 0;
  const resume = progress?.last?.chapter === chapter ? progress.last.concept : null;
  const stateOf = (k: number) => (isDone(k) ? "done" : isRead(k) ? "pending" : "");
  // What each concept looked like the last time this chapter was shown, so one
  // that changed since (yellow to green) animates into its new state.
  const seen = useMemo<Record<string, string>>(
    () => JSON.parse(sessionStorage.getItem(`seen:${id}/${chapter}`) ?? "{}"),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [id, chapter, plan],
  );
  useEffect(() => {
    if (!plan || !progress) return;
    const now = Object.fromEntries(plan.concepts.map((_, k) => [k, stateOf(k)]));
    sessionStorage.setItem(`seen:${id}/${chapter}`, JSON.stringify(now));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [id, chapter, plan, progress]);

  const current = outline?.chapters[chapter];

  // Show a cached map right away; never spend tokens without a click.
  useEffect(() => {
    setPlan(null);
    if (current?.mapped) api.chapterPlan(id, chapter).then(setPlan, fail);
  }, [id, chapter, current?.mapped, fail]);

  const map = async (regenerate: boolean) => {
    const mine = ++attempt.current;
    setMapping(true);
    try {
      const result = await api.chapterPlan(id, chapter, regenerate);
      if (mine !== attempt.current) return;
      setPlan(result);
      play("ready");
      // Start preparing the first lesson while the learner reads the map.
      if (result.concepts.length) api.lesson(id, chapter, 0).catch(() => {});
      setOutline((o) =>
        o && {
          ...o,
          chapters: o.chapters.map((c) =>
            c.index === chapter ? { ...c, mapped: true, concepts: result.concepts.length } : c,
          ),
        },
      );
      if (regenerate)
        updateProgress((p) => ({
          ...p,
          done: p.done.filter((d) => !d.startsWith(`${chapter}/`)),
          passed: p.passed.filter((d) => !d.startsWith(`${chapter}/`)),
        }));
    } catch (e) {
      if (mine === attempt.current) fail(e);
    } finally {
      if (mine === attempt.current) setMapping(false);
    }
  };

  // Switching chapters abandons an in-flight map for the old one.
  useEffect(() => {
    attempt.current++;
    setMapping(false);
  }, [chapter]);

  if (!outline) return null;
  return (
    <div className="book-layout">
      <aside className="sidebar">
        <div className="sidebar-head">
          <Cover bookId={outline.id} title={outline.title} author={outline.creators[0]} />
          <div>
            <h2>{outline.title}</h2>
            <div className="by">{outline.creators.join(", ") || "Unknown author"}</div>
          </div>
        </div>
        {outline.text_gone ? (
          <p className="by">The book's text isn't here. Add the same book file to read it and make new lessons.</p>
        ) : (
          <button className="btn read-book" onClick={() => onRead(null)}>
            <BookOpen size={14} /> Read the book
          </button>
        )}
        <button className="btn read-book" onClick={onMap}>
          <Orbit size={14} /> Book galaxy
        </button>
        <button className="btn read-book" onClick={onListen}>
          <Headphones size={14} /> Audiobook
        </button>
        {isPaper && (
          <button className="btn read-book" onClick={onResearch}>
            <FileText size={14} /> Research view
          </button>
        )}
        <button
          className="btn read-book"
          disabled={!plan?.concepts.length}
          onClick={() => onLesson(Math.max(0, plan!.concepts.findIndex((_, k) => !isDone(k))), outline.format, true)}
        >
          <Sparkles size={14} /> Make a comic
        </button>
        <p className="muted small">{plan ? "Turns a concept of this chapter into a comic." : "To make a comic, first map this chapter's concepts."}</p>
        <MangaShelf bookId={id} titles={{ [id]: outline.title }} />
        <div className="label">Chapters</div>
        <nav>
          {outline.chapters.map((c) => (
            <button
              key={c.index}
              className={`chapter-btn ${c.index === chapter ? "active" : ""} ${c.teachable ? "" : "matter"}`}
              aria-current={c.index === chapter}
              onClick={() => onChapter(c.index)}
            >
              <span className="chapter-num">{c.index + 1}</span>
              <span>{c.title}</span>
              {c.mapped && c.concepts > 0 ? (
                <Tip
                  text={`${doneIn(c.index)} of ${c.concepts} concepts complete${
                    readIn(c.index) > doneIn(c.index)
                      ? `, ${readIn(c.index) - doneIn(c.index)} still need their quiz`
                      : ""
                  }`}
                >
                <span
                  className={`chapter-progress ${readIn(c.index) > doneIn(c.index) ? "pending" : ""}`}
                  aria-label={`${doneIn(c.index)} of ${c.concepts} concepts complete${
                    readIn(c.index) > doneIn(c.index)
                      ? `, ${readIn(c.index) - doneIn(c.index)} still need their quiz`
                      : ""
                  }`}
                >
                  {doneIn(c.index)}/{c.concepts}
                </span>
                </Tip>
              ) : (
                c.mapped && <span className="mapped-dot" title="Concepts mapped" />
              )}
            </button>
          ))}
        </nav>
      </aside>

      <section className="chapter-panel">
        {current && (
          <div className="chapter-head">
            <div className="eyebrow">
              Chapter {chapter + 1} · {pageWord(outline.format, true)} {current.start_page + 1}–{current.end_page}
            </div>
            <h1>{current.title} <Help of="chapter" /></h1>
            {plan && <p className="summary">{plan.summary}</p>}
            {plan && (
              <div className="panel-actions">
                {(() => {
                  const firstUndone = plan.concepts.findIndex((_, k) => !isDone(k));
                  const target =
                    resume !== null && resume < plan.concepts.length && !isDone(resume)
                      ? resume
                      : firstUndone;
                  const fresh = resume === null && readIn(chapter) === 0;
                  return (
                    <button className="btn primary" onClick={() => onLesson(Math.max(0, target), outline.format)}>
                      {target === -1
                        ? "Review from the start"
                        : fresh
                          ? "Start learning"
                          : `Continue: concept ${target + 1}`}
                    </button>
                  );
                })()}
                <button className="btn ghost" onClick={onRecap}>
                  <FileText size={13} /> Chapter recap
                </button>
                {!outline.text_gone && (
                  <button className="btn ghost" disabled={mapping} onClick={() => map(true)}>
                    <RefreshCw size={13} /> Re-map concepts
                  </button>
                )}
              </div>
            )}
          </div>
        )}

        {mapping ? (
          <Thinking
            title="Mapping the ideas in this chapter…"
            tip="The AI is reading the chapter and pulling out the concepts worth learning, in order. Long chapters are read in parts, so this can take a minute or two."
            onCancel={() => {
              attempt.current++;
              setMapping(false);
            }}
          />
        ) : plan ? (
          <div className="path">
            {plan.concepts.map((c, i) => (
              <div className="concept-wrap" key={i}>
                <button
                  className={`concept ${isDone(i) ? "done" : isRead(i) ? "pending" : ""}`}
                  style={{ animationDelay: `${i * 70}ms` }}
                  onClick={() => onLesson(i, outline.format)}
                >
                  <Tip text={isRead(i) && !isDone(i) ? "Read, but the quiz isn't passed yet" : undefined}>
                  <motion.span
                    className="concept-orb"
                    aria-label={isDone(i) ? "Complete" : isRead(i) ? "Read, quiz not passed yet" : undefined}
                    initial={
                      progress && seen[i] !== undefined && seen[i] !== stateOf(i) && stateOf(i)
                        ? { scale: 0.6, backgroundColor: ORB[seen[i]] ?? ORB[""] }
                        : false
                    }
                    animate={stateOf(i) ? { scale: 1, backgroundColor: ORB[stateOf(i)] } : { scale: 1 }}
                    transition={{
                      scale: { type: "spring", stiffness: 380, damping: 11, delay: 0.3 + i * 0.07 },
                      backgroundColor: { duration: 0.6, delay: 0.3 + i * 0.07 },
                    }}
                  >
                    {isDone(i) ? <Check size={15} strokeWidth={3} /> : isRead(i) ? "!" : i + 1}
                  </motion.span>
                  </Tip>
                  <span>
                    <h3 aria-level={2}>{c.title}</h3>
                    <p>{c.why}</p>
                    <span className="difficulty" aria-label={`Difficulty ${c.difficulty} of 3`}>
                      {[1, 2, 3].map((d) => (
                        <i key={d} className={d <= c.difficulty ? "on" : ""} />
                      ))}
                      &nbsp;{["", "Foundational", "Intermediate", "Advanced"][c.difficulty]}
                    </span>
                  </span>
                  <ChevronRight className="go" size={18} />
                </button>
                {!outline.text_gone && (
                  <Tip text="Read the pages this concept comes from">
                    <button className="btn ghost read-pages" onClick={() => onRead(i)}>
                      <BookOpen size={13} /> Read pages
                    </button>
                  </Tip>
                )}
              </div>
            ))}
          </div>
        ) : (
          current && (
            outline.text_gone ? (
              <div className="map-cta">
                <h3 aria-level={2}>No lessons for this chapter</h3>
                <p>There are none yet, and the book's text isn't here to make them from.</p>
              </div>
            ) : !current.teachable ? (
              <div className="map-cta">
                <h3 aria-level={2}>Not a chapter</h3>
                <p>
                  “{current.title}” is front or back matter, not a chapter, so it's skipped. Its{" "}
                  {pageWord(outline.format, true)} are still in the book if you want to read them.
                </p>
              </div>
            ) : (
            <div className="map-cta">
              <h3 aria-level={2}>Turn this chapter into lessons</h3>
              <p>
                The AI reads {pageWord(outline.format, true)} {current.start_page + 1}–{current.end_page} and breaks them into
                the core concepts, in the order to learn them. Each concept becomes an interactive
                lesson.
              </p>
              <button className="btn primary" onClick={() => map(false)}>
                Map the concepts
              </button>
            </div>
            )
          )
        )}
      </section>
    </div>
  );
}

// ---------------------------------------------------------------- settings

// Endpoint presets only; prices and models change, so the user types them.
type Preset = { name: string; url: string; model: string; input: number; output: number; keyPrefix?: string };
// ponytail: default models and $/1M prices are rounded-up estimates that only
// feed the spending-limit guard; users can override them under Advanced.
const PRESETS: Preset[] = [
  { name: "OpenAI", url: "https://api.openai.com/v1", model: "gpt-5-mini", input: 0.25, output: 2 },
  { name: "Anthropic", url: "https://api.anthropic.com/v1", model: "claude-haiku-5-5", input: 1, output: 5, keyPrefix: "sk-ant-" },
  { name: "DeepSeek", url: "https://api.deepseek.com/v1", model: "deepseek-chat", input: 0.6, output: 1.7 },
  { name: "OpenRouter", url: "https://openrouter.ai/api/v1", model: "deepseek/deepseek-chat", input: 0.6, output: 1.7, keyPrefix: "sk-or-" },
  { name: "Groq", url: "https://api.groq.com/openai/v1", model: "llama-3.3-70b-versatile", input: 0.6, output: 0.8, keyPrefix: "gsk_" },
];
const DEFAULT_BUDGET_USD = 5;

type SettingsTab = "ai" | "manga" | "you" | "voice" | "models" | "internet" | "copy" | "sync" | "plugins" | "storage" | "backups" | "privacy" | "report" | "look";
const ADVANCED_TABS = new Set<SettingsTab>(["manga", "copy", "sync", "plugins"]);
const SETTINGS: [string, [SettingsTab, string, LucideIcon][]][] = [
  ["AI", [["ai", "AI provider", Cpu], ["models", "Models", Package], ["manga", "Comics and pictures", Brush]]],
  ["Reading", [["you", "You and learning", UserRound], ["voice", "Voice and sound", AudioLines], ["look", "Appearance", SunMoon]]],
  ["Library", [["backups", "Backups", DatabaseBackup], ["copy", "Library copy", FolderOutput], ["sync", "Note sync", FolderSync], ["storage", "Storage", HardDrive]]],
  ["Connections", [["privacy", "Privacy", ShieldCheck], ["internet", "Internet", Globe], ["plugins", "Plugins", Puzzle]]],
  ["Help", [["report", "Test and report", LifeBuoy]]],
];

// URL.canParse needs Safari 17, and macOS 13.3 has 16.4.
function hostOf(address: string) {
  try {
    return new URL(address).host;
  } catch {
    return "this address";
  }
}

function SettingsModal({
  reason,
  start = "ai",
  startLocal = null,
  onClose,
  onKit,
  onGuide,
  onStudy,
  fail,
}: {
  reason: string;
  start?: SettingsTab;
  /** Open on the local AI (true) or the cloud one (false); null shows the saved choice. */
  startLocal?: boolean | null;
  onClose: () => void;
  onKit: () => void;
  onGuide: () => void;
  onStudy: () => void;
  fail: (e: unknown) => void;
}) {
  const focusBack = useFocusBack();
  const [said, setProblem] = useState(reason);
  const [s, setS] = useState<SettingsData | null>(null);
  const [key, setKey] = useState("");
  const [stored, setStored] = useState<ProviderKey>({ saved: false, old: false });
  const [useOld, setUseOld] = useState(false);
  const [looks, setLooks] = useState(0);
  const [saving, setSaving] = useState(false);
  const [advanced, setAdvanced] = useState(false);
  const [tab, setTab] = useState<SettingsTab>(start);
  const [showAdvanced, setShowAdvanced] = useState(ADVANCED_TABS.has(start));
  // What brought the learner here belongs to the page it opened.
  const problem = said === reason && tab !== start ? "" : said;
  const pane = useRef<HTMLDivElement | null>(null);
  // From a button inside a page of Settings, which goes away with its page.
  const goTo = (to: SettingsTab) => (setTab(to), pane.current?.focus());
  // A button that turns off while it works, or goes away after, drops the keyboard's place. Give it back.
  // A ref and not an effect: the pane is drawn later than this component.
  const keepPlace = useCallback((box: HTMLDivElement) => {
    pane.current = box;
    let last: HTMLElement | null = null;
    const keep = (e: FocusEvent) => void (last = e.target as HTMLElement);
    const seen = new MutationObserver(() => {
      if (!last || ![document.body, box.closest("[role=dialog]")].includes(document.activeElement as HTMLElement)) return;
      if (!last.isConnected) box.focus();
      else if (!last.matches(":disabled")) last.focus();
    });
    box.addEventListener("focusin", keep);
    seen.observe(box, { subtree: true, childList: true, attributeFilter: ["disabled"] });
    return () => (box.removeEventListener("focusin", keep), seen.disconnect());
  }, [tab]);
  const [local, setLocal] = useState(false);

  const load = useCallback(() => {
    api.getSettings().then((loaded) => {
      // Fill whatever is missing from the provider's preset (first run, or settings
      // saved by an older version that stored only the URL), so a key is enough.
      const p = PRESETS.find((x) => x.url === loaded.base_url) ?? (loaded.base_url ? null : PRESETS[0]);
      if (p) {
        loaded = {
          ...loaded,
          base_url: p.url,
          model: loaded.model || p.model,
          input_price: loaded.input_price || p.input,
          output_price: loaded.output_price || p.output,
        };
      }
      if (loaded.budget_usd === null) loaded = { ...loaded, budget_usd: DEFAULT_BUDGET_USD };
      setS(loaded);
      setLocal(startLocal ?? !!loaded.local_model);
      // The address may be another one now: a key typed for the last one must not go to it.
      setKey("");
      setLooks((n) => n + 1);
    }, fail);
  }, [fail, startLocal]);
  useEffect(load, [load]);
  // Each address has its own key, so look again whenever the address changes.
  const address = s?.base_url;
  useEffect(() => {
    setStored({ saved: false, old: false });
    setUseOld(false);
    if (address === undefined) return;
    let current = true;
    // Wait for a typed address to settle: each look reads the keychain.
    const wait = setTimeout(() => api.providerKey(address).then((k) => current && setStored(k), fail), 250);
    return () => {
      current = false;
      clearTimeout(wait);
    };
  }, [address, looks, fail]);
  // A save in progress can't be taken back by closing the window.
  const close = () => {
    if (!saving) onClose();
  };

  if (!s) return null;
  const set = (patch: Partial<SettingsData>) => setS({ ...s, ...patch });
  const num = (v: string) => (v === "" ? 0 : Number(v));
  const preset = PRESETS.find((p) => p.url === s.base_url);
  const choose = (p: Preset) =>
    set({ base_url: p.url, model: p.model, input_price: p.input, output_price: p.output });
  // Keys with a recognisable prefix pick their provider automatically.
  const pasteKey = (value: string) => {
    setKey(value);
    const match = PRESETS.find((p) => p.keyPrefix && value.trim().startsWith(p.keyPrefix));
    if (match && match !== preset) choose(match);
  };
  const host = preset?.name ?? hostOf(s.base_url);
  const forget = async () => {
    try {
      await api.forgetProviderKey(stored.saved ? s.base_url : null);
      const { revision } = await api.getSettings();
      // Also changed elsewhere: show what is there now.
      if (revision > s.revision + 1) load();
      else setS((now) => now && { ...now, revision });
      setLooks((n) => n + 1);
    } catch (e) {
      setProblem(errorText(e));
    }
  };
  const save = async () => {
    if (local && !s.local_model) {
      setProblem("Download a model below and pick it, or switch back to a cloud provider.");
      return;
    }
    setSaving(true);
    try {
      await api.saveSettings({
        base_url: s.base_url,
        model: s.model,
        input_price: s.input_price,
        output_price: s.output_price,
        budget_usd: s.budget_usd ?? 0,
        api_key: local ? "" : key,
        use_old_key: !local && useOld && !key.trim(),
        revision: s.revision,
        local_model: local ? s.local_model : null,
      });
      onClose();
    } catch (e) {
      const text = errorText(e);
      setProblem(text);
      // Changed elsewhere since this form was filled: show what is there now.
      if (text.includes("Nothing was saved")) load();
    } finally {
      setSaving(false);
    }
  };

  return (
    <Dialog.Root open onOpenChange={(open) => !open && close()}>
      <Dialog.Portal>
        <Dialog.Overlay className="overlay">
          <Dialog.Content
            className="modal settings"
            aria-describedby={undefined}
            // Start in the key field, not on the first provider chip.
            onCloseAutoFocus={focusBack}
            onOpenAutoFocus={(e) => {
              e.preventDefault();
              const dialog = e.currentTarget as HTMLElement;
              (dialog.querySelector<HTMLElement>("input[type=password]") ?? dialog).focus();
            }}
          >
            <nav className="settings-nav" aria-label="Settings sections">
              <Dialog.Title asChild>
                <h2>Settings</h2>
              </Dialog.Title>
              {SETTINGS.map(([group, entries]) => (
                <div key={group} className="settings-group" role="group" aria-label={group}>
                  <p aria-hidden>{group}</p>
                  {entries
                    .filter(([id]) => showAdvanced || !ADVANCED_TABS.has(id))
                    .map(([id, label, Icon]) => (
                      <button key={id} className={tab === id ? "on" : ""} aria-current={tab === id} onClick={() => setTab(id)}>
                        <Icon size={15} /> {label}
                      </button>
                    ))}
                  {group === "Help" && (
                    <>
                      <button disabled={saving} onClick={onGuide}>
                        <Compass size={15} /> Getting started
                      </button>
                      {showAdvanced && (
                        <button disabled={saving} onClick={onKit}>
                          <SwatchBook size={15} /> Component library
                        </button>
                      )}
                    </>
                  )}
                </div>
              ))}
              <button className="settings-more" onClick={() => setShowAdvanced((open) => !open)}>
                {showAdvanced ? "Hide advanced settings" : "Show advanced settings"}
              </button>
            </nav>
            <div className="settings-pane" ref={keepPlace} tabIndex={-1} role="region" aria-label={SETTINGS.flatMap(([, tabs]) => tabs).find(([t]) => t === tab)?.[1]}>
            <Broken key={tab}>
            {tab === "manga" ? (
              <MangaSettingsPane reason={problem} />
            ) : tab === "you" ? (
              <ProfileSettings onPrivacy={() => goTo("privacy")} />
            ) : tab === "voice" ? (
              <VoiceSettings onModels={() => goTo("models")} />
            ) : tab === "models" ? (
              <ModelsSettings kinds={["embed", "stt", "tts"]} />
            ) : tab === "internet" ? (
              <OutsideSettings fail={fail} />
            ) : tab === "copy" ? (
              <CopySettings fail={fail} />
            ) : tab === "sync" ? (
              <NoteSync />
            ) : tab === "plugins" ? (
              <Plugins />
            ) : tab === "storage" ? (
              <StorageSettings reason={problem} onGo={goTo} />
            ) : tab === "privacy" ? (
              <PrivacySettings reason={problem} onStorage={() => goTo("storage")} />
            ) : tab === "backups" ? (
              <BackupSettings fail={fail} />
            ) : tab === "look" ? (
              <Appearance />
            ) : tab === "report" ? (
              <ReportSettings onStudy={onStudy} />
            ) : (
            <>
            <h3>AI provider <Help of="ai" /></h3>
            <div className="segmented" role="radiogroup" aria-label="Where the AI runs">
              <button role="radio" aria-checked={!local} className={!local ? "on" : ""} onClick={() => setLocal(false)}>
                <Cloud size={14} /> Cloud provider
              </button>
              <button role="radio" aria-checked={local} className={local ? "on" : ""} onClick={() => setLocal(true)}>
                <Laptop size={14} /> On this computer
              </button>
            </div>
            {problem && (
              <p className="problem" role="alert">
                {problem}
              </p>
            )}
            {local ? (
              <>
                <p className="note">
                  <Info size={14} /> A cloud provider (OpenAI, Anthropic or DeepSeek) usually builds clearer
                  lessons and better quizzes, much faster, for a few cents a chapter. A local model is free,
                  private and works offline, but it is slower, needs a lot of memory, and its lessons are
                  simpler. Both work; pick what matters more to you.
                </p>
                <ModelsSettings kinds={["llm"]} chosen={s.local_model} onChoose={(id) => set({ local_model: id })} />
              </>
            ) : (
            <>
            <p className="sub">
              Pick your provider and paste its API key. The key stays in your {SYSTEM_KEYCHAIN} and is
              only ever sent to {host}: once when you save it, to check it, and then with each request.
              Lessons and answers also send text from your book and what you write. Your learning profile is sent only if you allow it in Privacy.
            </p>
            <div className="presets">
              {PRESETS.map((p) => (
                <button key={p.name} className={`chip ${s.base_url === p.url ? "on" : ""}`} onClick={() => choose(p)}>
                  {p.name}
                </button>
              ))}
              {!preset && <span className="chip on">Custom</span>}
            </div>
            <label className="field">
              <span>API key {stored.saved && <b className="saved"><Check size={11} strokeWidth={3} /> saved</b>}</span>
              <input
                type="password"
                value={key}
                placeholder={
                  stored.saved ? "Key saved. Paste a new one only to replace it" : `Paste your ${preset ? `${preset.name} ` : ""}API key`
                }
                onChange={(e) => pasteKey(e.target.value)}
              />
            </label>
            {stored.old && !key.trim() && (
              <label className="switch-row">
                <span>
                  <strong>Use your earlier key for {host}</strong>
                  <span className="muted">
                    An earlier version saved a key without noting its provider. Turn this on only if the key is from {host}.
                  </span>
                </span>
                <input type="checkbox" role="switch" className="switch" checked={useOld} onChange={(e) => setUseOld(e.target.checked)} />
              </label>
            )}
            {(stored.saved || stored.old) && (
              <div>
                <button type="button" className="link-btn" disabled={saving} onClick={forget}>
                  {stored.saved ? `Remove the key for ${host}` : "Remove the earlier key"}
                </button>
              </div>
            )}
            <Collapsible.Root open={advanced} onOpenChange={setAdvanced}>
              <Collapsible.Trigger className="link-btn">
                {advanced ? "Hide advanced" : "Advanced"}: model, endpoint, prices, spending limit
              </Collapsible.Trigger>
              <Collapsible.Content className="advanced">
                  <label className="field">
                    <span>Model</span>
                    <input value={s.model} onChange={(e) => set({ model: e.target.value })} />
                  </label>
                  <label className="field">
                    <span>API base URL (any OpenAI-compatible API)</span>
                    <input value={s.base_url} onChange={(e) => set({ base_url: e.target.value })} />
                  </label>
                  <div className="grid-3">
                    <label className="field">
                      <span>Input $ / 1M tokens</span>
                      <input type="number" min="0" step="0.01" value={s.input_price || ""} onChange={(e) => set({ input_price: num(e.target.value) })} />
                    </label>
                    <label className="field">
                      <span>Output $ / 1M tokens</span>
                      <input type="number" min="0" step="0.01" value={s.output_price || ""} onChange={(e) => set({ output_price: num(e.target.value) })} />
                    </label>
                    <label className="field">
                      <span>Spending limit $</span>
                      <input type="number" min="0" step="1" placeholder="0: off" value={s.budget_usd || ""} onChange={(e) => set({ budget_usd: num(e.target.value) })} />
                    </label>
                  </div>
              </Collapsible.Content>
            </Collapsible.Root>
            <p className="spend">
              Spent so far: ${s.spent_usd.toFixed(2)} of your ${s.budget_usd} limit.{" "}
              {s.budget_usd
                ? `Saving allows requests to ${host} up to this limit. Any over it are blocked before anything is sent. Set it to 0 to turn the provider off.`
                : "At 0 the provider is off: nothing is sent, not even a new key to check it."}
            </p>
            </>
            )}
            </>
            )}
            {tab !== "ai" ? (
              <div className="modal-actions">
                <Dialog.Close className="btn ghost">Done</Dialog.Close>
              </div>
            ) : (
            <div className="modal-actions">
              <Dialog.Close className="btn ghost" disabled={saving}>Cancel</Dialog.Close>
              <button className="btn primary" disabled={saving} onClick={save}>
                {saving ? ((key.trim() || useOld) && !local && s.budget_usd ? "Checking key…" : "Saving…") : "Save"}
              </button>
            </div>
            )}
            </Broken>
            </div>
          </Dialog.Content>
        </Dialog.Overlay>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

/** The window colors for a book: background, text and accent all derived from one softened cover color (see palette.ts). */

/** Read aloud and answer by voice; applies at once. Models come from the Models tab. */
function VoiceSettings({ onModels }: { onModels: () => void }) {
  const [p, setP] = useState<VoicePrefs>(voicePrefs);
  const [sounds, setSounds] = useState(soundsOn);
  const [voices, setVoices] = useState(localVoices);
  const [installed, setInstalled] = useState<VoiceModel[]>([]);
  const [testing, setTesting] = useState<string | null>(null);
  const halt = useRef<() => void>(() => {});
  useEffect(() => {
    const load = () => setVoices(localVoices());
    speechSynthesis.addEventListener("voiceschanged", load);
    api.voiceModels().then((all) => {
      const ok = all.filter((m) => m.installed);
      setInstalled(ok);
      // A model deleted since it was picked falls back to the default.
      const now = voicePrefs();
      const fix = {
        engine: ok.some((m) => m.id === now.engine) ? now.engine : "",
        stt: ok.some((m) => m.id === now.stt) ? now.stt : "",
      };
      if (fix.engine !== now.engine || fix.stt !== now.stt) {
        saveVoicePrefs({ ...now, ...fix });
        setP({ ...now, ...fix });
      }
    }, () => {});
    return () => {
      speechSynthesis.removeEventListener("voiceschanged", load);
      halt.current();
    };
  }, []);
  const tts = installed.filter((m) => m.kind === "tts");
  const stt = installed.filter((m) => m.kind === "stt");
  const set = (patch: Partial<VoicePrefs>) => {
    const next = { ...p, ...patch };
    setP(next);
    saveVoicePrefs(next);
  };
  const test = () => {
    halt.current();
    setTesting(null);
    halt.current = say(["Here is how your lessons will sound."], () => setTesting(null), (e) => setTesting(e ? errorText(e) : null), p);
    if (p.engine) setTesting("Loading the voice…");
  };
  return (
    <>
      <h3>Voice</h3>
      <p className="sub">Voices and recordings are made and kept on your computer. If you answer by voice, the written text of your answer goes to your AI provider like a typed one.</p>
      <section className="setting">
        <label className="switch-row">
          <span>
            <strong>Sounds</strong>
            <span className="muted">A soft chime when you complete a concept or something is ready, and a tick when a highlight is saved.</span>
          </span>
          <input
            type="checkbox"
            role="switch"
            className="switch"
            checked={sounds}
            onChange={(e) => {
              setSoundsOn(e.target.checked);
              setSounds(e.target.checked);
              if (e.target.checked) play("done");
            }}
          />
        </label>
      </section>
      <section className="setting">
        <label className="switch-row">
          <span>
            <strong>Read lessons aloud</strong>
            <span className="muted">
              Adds a Listen button to every lesson. Uses your system's voices, or a more natural voice model
              you download in Models.
            </span>
          </span>
          <input type="checkbox" role="switch" className="switch" checked={p.listen} onChange={(e) => set({ listen: e.target.checked })} />
        </label>
        {p.listen && (
          <div className="grid-2">
            <label className="field">
              <span>Voice</span>
              <select
                value={p.engine ? `model:${p.engine}` : p.voice}
                onChange={(e) =>
                  e.target.value.startsWith("model:")
                    ? set({ engine: e.target.value.slice(6) })
                    : set({ engine: "", voice: e.target.value })
                }
              >
                {tts.length > 0 && (
                  <optgroup label="Downloaded voice models">
                    {tts.map((m) => (
                      <option key={m.id} value={`model:${m.id}`}>
                        {m.name}
                      </option>
                    ))}
                  </optgroup>
                )}
                <optgroup label="System voices">
                  <option value="">System default</option>
                  {voices.map((v) => (
                    <option key={v.voiceURI} value={v.voiceURI}>
                      {v.name.replace(/^Microsoft /, "").replace(/ - .*$/, "")} ({v.lang})
                    </option>
                  ))}
                </optgroup>
              </select>
            </label>
            <label className="field">
              <span>Speed {p.rate.toFixed(1)}x</span>
              <input type="range" min="0.7" max="1.6" step="0.1" value={p.rate} onChange={(e) => set({ rate: Number(e.target.value) })} />
            </label>
            <button className="btn" onClick={test}>
              <Volume2 size={13} /> Test voice
            </button>
            {testing && <p className="muted small">{testing}</p>}
          </div>
        )}
      </section>
      <AudioStorage />
      <section className="setting">
        <label className={`switch-row ${stt.length ? "" : "disabled"}`}>
          <span>
            <strong>Answer by voice</strong>
            <span className="muted">
              Adds a microphone to the chat and to your explanations. Your voice is turned into text by
              a speech-to-text model on this computer.
            </span>
          </span>
          <input
            type="checkbox"
            role="switch"
            className="switch"
            checked={!!p.stt}
            disabled={!stt.length}
            onChange={(e) => set({ stt: e.target.checked ? stt[0].id : "" })}
          />
        </label>
        {!stt.length ? (
          <button className="link-btn" onClick={onModels}>
            Download a speech-to-text model in Models first
          </button>
        ) : (
          p.stt && (
            <label className="field">
              <span>Speech model</span>
              <select value={p.stt} onChange={(e) => set({ stt: e.target.value })}>
                {stt.map((m) => (
                  <option key={m.id} value={m.id}>
                    {m.name}
                  </option>
                ))}
              </select>
            </label>
          )
        )}
      </section>
    </>
  );
}

function Rating({ label, value }: { label: string; value: number }) {
  return (
    <span className="rating" aria-label={`${label} ${value} of 5`} title={`${label} ${value} of 5`}>
      <span className="rating-label">{label}</span>
      <span className="dots" aria-hidden>
        {[1, 2, 3, 4, 5].map((i) => (
          <i key={i} className={i <= value ? "on" : ""} />
        ))}
      </span>
    </span>
  );
}

type Kind = VoiceModel["kind"];
const GROUPS: Record<Kind, [string, string]> = {
  llm: ["Local AI models", "Ranked for your computer. Download one, then pick it and press Save."],
  stt: ["Speech to text", "Turns your voice into text, for answering by voice."],
  tts: ["Text to speech", "Reads lessons aloud with a more natural voice than the system one."],
  embed: ["Search by meaning", "Search always matches words. With this model it also finds passages that say the same thing in other words."],
};

/** How well an AI model fits this much memory: runs well, runs slowly, or too big. */
const fit = (need: number, have: number) => (have <= 0 || have >= need ? "good" : have >= need * 0.75 ? "tight" : "no");

/** Local models: compare, download into the app's folder, delete; AI models can also be picked. */
function ModelsSettings({
  kinds,
  chosen,
  onChoose,
}: {
  kinds: Kind[];
  chosen?: string | null;
  onChoose?: (id: string | null) => void;
}) {
  const [memory, setMemory] = useState(0);
  const [models, setModels] = useState<VoiceModel[] | null>(null);
  const [progress, setProgress] = useState<Record<string, ModelProgress>>({});
  const [busy, setBusy] = useState<Record<string, boolean>>({});
  const [problem, setProblem] = useState<Record<string, string>>({});
  const [speed, setSpeed] = useState<Record<string, string>>({});
  const [folder, setFolder] = useState("");
  const refresh = useCallback(() => api.voiceModels().then(setModels, () => setModels([])), []);
  useEffect(() => {
    refresh();
    api.modelsFolder().then(setFolder, () => {});
    api.memoryGb().then(setMemory, () => {});
    const off = listen<ModelProgress>("model-progress", (e) => setProgress((p) => ({ ...p, [e.payload.id]: e.payload })));
    return () => {
      off.then((f) => f());
    };
  }, [refresh]);
  const run = async (id: string, job: () => Promise<void>) => {
    setBusy((b) => ({ ...b, [id]: true }));
    setProblem((p) => ({ ...p, [id]: "" }));
    try {
      await job();
    } catch (e) {
      const text = errorText(e);
      if (!/cancelled/i.test(text)) setProblem((p) => ({ ...p, [id]: text }));
    } finally {
      setBusy((b) => ({ ...b, [id]: false }));
      setProgress((p) => ({ ...p, [id]: undefined as unknown as ModelProgress }));
      refresh();
    }
  };
  if (!models) return null;
  const rank = { good: 0, tight: 1, no: 2 };
  // The best model that runs well here: the highest quality, then the smallest.
  const best = models
    .filter((m) => m.kind === "llm" && fit(m.ram_gb, memory) === "good")
    .sort((a, b) => b.quality - a.quality || a.download - b.download)[0]?.id;
  const group = (kind: Kind) => (
    <section className="setting" key={kind}>
      <h4>{GROUPS[kind][0]}</h4>
      <p className="muted small">
        {GROUPS[kind][1]}
        {kind === "llm" && memory > 0 && ` This computer has ${Math.round(memory)} GB of memory.`}
      </p>
      <div className="model-list">
        {models
          .filter((m) => m.kind === kind)
          .sort((a, b) => (kind === "llm" ? rank[fit(a.ram_gb, memory)] - rank[fit(b.ram_gb, memory)] : 0))
          .map((m) => {
            const f = fit(m.ram_gb, memory);
            const p = progress[m.id];
            const share = p ? Math.min(1, p.done / (p.total || m.download)) : 0;
            return (
              <div key={m.id} className={`model ${m.installed ? "installed" : ""}`}>
                <div className="model-main">
                  <div className="model-name">
                    <strong>{m.name}</strong>
                    <span className="muted"> · {m.by}</span>
                    {m.installed && <span className="badge good"><Check size={11} strokeWidth={3} /> Installed</span>}
                    {m.id === best && <span className="badge accent">Best for this computer</span>}
                  </div>
                  <div className="muted small">{m.languages}. {m.blurb}</div>
                  <div className="muted small">License: {m.license}.</div>
                  <div className="model-meta">
                    <Rating label="Quality" value={m.quality} />
                    <Rating label="Speed" value={m.speed} />
                    <span className="model-size">{m.installed ? `${size(m.on_disk)} on disk` : `${size(m.download)} download`}</span>
                    {kind === "llm" && (
                      <span className={`model-fit ${f}`}>
                        {f === "good"
                          ? `Needs ${m.ram_gb} GB memory`
                          : f === "tight"
                            ? `Needs ${m.ram_gb} GB, will be slow here`
                            : `Needs ${m.ram_gb} GB, too big for this computer`}
                      </span>
                    )}
                  </div>
                  {busy[m.id] && (
                    <div className="model-progress" role="progressbar" aria-valuenow={Math.round(share * 100)} aria-label={`Downloading ${m.name}`}>
                      <div style={{ width: `${p?.stage === "unpack" ? 100 : share * 100}%` }} />
                      <span>
                        {p?.stage === "unpack"
                          ? "Unpacking…"
                          : p?.stage === "engine"
                            ? `Getting the llama.cpp engine first: ${size(p.done)} of ${size(p.total)}`
                            : p
                              ? `${size(p.done)} of ${size(p.total)}`
                              : "Starting…"}
                      </span>
                    </div>
                  )}
                  {problem[m.id] && <p className="problem small" role="alert">{problem[m.id]}</p>}
                  {speed[m.id] && <p className="muted small" role="status">{speed[m.id]}</p>}
                </div>
                <div className="model-actions">
                  {busy[m.id] ? (
                    <button className="btn ghost" disabled={p?.stage === "unpack"} onClick={() => api.cancelModelDownload(m.id)}>
                      Cancel
                    </button>
                  ) : m.installed ? (
                    <>
                      {onChoose && (
                        <button
                          className={`btn ${chosen === m.id ? "primary" : ""}`}
                          aria-pressed={chosen === m.id}
                          onClick={() => onChoose(m.id)}
                        >
                          {chosen === m.id ? <><Check size={13} /> In use</> : "Use this"}
                        </button>
                      )}
                      {kind === "llm" && f !== "no" && (
                        <button
                          className="btn ghost"
                          disabled={speed[m.id] === "Testing…"}
                          onClick={() => {
                            setSpeed((s) => ({ ...s, [m.id]: "Testing…" }));
                            api.testModelSpeed(m.id).then(
                              (line) => setSpeed((s) => ({ ...s, [m.id]: line })),
                              (e) => setSpeed((s) => ({ ...s, [m.id]: String(e) })),
                            );
                          }}
                        >
                          Test speed
                        </button>
                      )}
                      <button
                        className="btn ghost danger"
                        onClick={() => run(m.id, async () => {
                          await api.deleteModel(m.id);
                          if (chosen === m.id) onChoose?.(null);
                        })}
                      >
                        <Trash2 size={13} /> Delete
                      </button>
                    </>
                  ) : (
                    <button className="btn" onClick={() => run(m.id, () => api.downloadModel(m.id))}>
                      <Download size={13} /> Download
                    </button>
                  )}
                </div>
              </div>
            );
          })}
      </div>
    </section>
  );
  return (
    <>
      {!onChoose && (
        <>
          <h3>Models</h3>
          <p className="sub">
            Open models that run on your computer. Pick by size and quality; you can delete one any time
            to free the space. Ratings are a rough guide from published results.
          </p>
        </>
      )}
      {kinds.map(group)}
      {folder && <p className="muted small models-folder">Saved in the app's own folder: {folder}</p>}
    </>
  );
}
