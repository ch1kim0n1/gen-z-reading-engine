// Settings, Privacy (ADR 0017): what may leave this computer, what did, and
// deleting what the app learned about the learner.
import { useEffect, useRef, useState, type ReactNode } from "react";
import { Trash2 } from "lucide-react";
import { api, errorText, type PrivacyView, type SentRequest } from "./api";
import { count } from "./Copy";
import { OlderFilesSection } from "./OlderFiles";
import { COMPUTER, DISK_COPIES, DISK_LOCK, SYSTEM_KEYCHAIN } from "./os";

/** A button that asks once more before it acts. Focus follows the question. */
export function AskFirst({ label, ask, yes, disabled, onYes }: {
  label: ReactNode;
  ask: string;
  yes: string;
  disabled?: boolean;
  onYes: () => void;
}) {
  const [asking, setAsking] = useState(false);
  const opener = useRef<HTMLButtonElement>(null);
  const was = useRef(false);
  useEffect(() => {
    if (was.current && !asking) opener.current?.focus();
    was.current = asking;
  }, [asking]);
  if (!asking)
    return (
      <button ref={opener} className="btn ghost danger" disabled={disabled} onClick={() => setAsking(true)}>
        {label}
      </button>
    );
  return (
    <div className="ask-first" role="group" aria-label={yes}>
      <p id="ask-first">{ask}</p>
      <div className="row">
        <button className="btn" autoFocus aria-describedby="ask-first" onClick={() => setAsking(false)}>
          Cancel
        </button>
        <button className="btn ghost danger" disabled={disabled} onClick={() => (setAsking(false), onYes())}>
          {yes}
        </button>
      </div>
    </div>
  );
}

/** What each kind of request held, in the learner's words. */
const SENT: Record<string, string> = {
  ask: "A question you asked, with text from the book",
  "explain-back": "Your own explanation, to check it",
  assessment: "Text from the book, to write a check",
  grade: "Your answers, to grade them",
  diagnose: "A quiz answer, to explain it",
  lesson: "Text from the book, for a lesson",
  "lesson-shape": "Text from the book, to plan a lesson",
  "lesson-block": "Part of a lesson, to write it again",
  rewrite: "Part of a lesson, to rewrite it",
  expand: "Part of a lesson, to go deeper",
  translate: "Part of a lesson, to translate it",
  "chapter-notes": "Text from the book, for chapter notes",
  "chapter-plan": "Text from the book, to map a chapter",
  "book map": "Text from the book, for its map",
  "book-labels": "Title, author, chapter names and your collection and tag names, to suggest labels",
  comic: "Text from the book, for a storyboard",
  "illustration-scene": "Part of a lesson, to describe a picture",
  drawing: "A scene or storyboard, to draw it",
  picture: "A cover or thumbnail from its catalog",
  "book search": "A topic, to find books",
  "paper search": "Your search words, to find papers",
  "paper download": "A paper you added",
  "video search": "A topic, to find videos",
  "video details": "The numbers of the videos found, to show their titles",
  "video check": "A video's number, to see if it is still there",
  "new version": "A check for a new version of the app",
  update: "The download of a new version, after you asked for it",
  narration: "A lesson, to write what is read aloud",
  "compare-books": "Concept names and notes, to compare books",
  path: "Your objective and concept names, for a path",
  "paper-report": "Text from the paper, for its report",
  "paper-check": "Text from the paper, to check its report",
  "source-picks": "A topic and search results, to choose sources",
  "video-picks": "A concept and search results, to choose videos",
  "key check": "Your key, to check it",
  "model download": "A model download",
  "video player": "A video you played",
};

type Group = SentRequest & { times: number };

/** The same request to the same place, many times in a row, is one line. */
export function grouped(sent: SentRequest[]): Group[] {
  const out: Group[] = [];
  for (const s of sent) {
    const last = out[out.length - 1];
    if (last && last.to === s.to && last.what === s.what && last.books.join() === s.books.join()) {
      last.times += 1;
      last.chars += s.chars;
    } else out.push({ ...s, times: 1 });
  }
  return out;
}

const when = (at: string) => new Date(at).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });

export function PrivacySettings({ reason, onStorage }: { reason?: string; onStorage: () => void }) {
  const [p, setP] = useState<PrivacyView | null>(null);
  const [status, setStatus] = useState("");
  const list = useRef<HTMLHeadingElement>(null);
  useEffect(() => void api.privacy().then(setP, (e) => setStatus(errorText(e))), []);
  if (!p) return <p className="hint" role="status">{status || "Loading…"}</p>;
  const save = (change: Promise<PrivacyView>, done = "") =>
    change.then((now) => (setP(now), setStatus(done)), (e) => setStatus(errorText(e)));
  return (
    <>
      <h3>Privacy</h3>
      {reason && <p className="problem" role="alert">{reason}</p>}
      <p className="sub">
        {p.cloud
          ? `Your AI runs at ${p.cloud}. It gets the text it needs from a book for each lesson or answer, and what you write to it.`
          : "Your AI runs on this computer, or none is set up. The choices here apply when a cloud AI is used."}
      </p>

      <section className="setting">
        <label className="switch-row">
          <span>
            <strong>Let a cloud AI use my learning profile</strong>
            <span className="muted">
              Sends your goals, level, interests, how you like to learn, the teacher you described and what the app noticed you misunderstood with each lesson request.
              Off: lessons from a cloud AI are written without it. An AI on this computer always uses it.
              A lesson already written with it can hold an example from your interests, and goes along when you ask for a change to that lesson.
            </span>
          </span>
          <input
            type="checkbox"
            role="switch"
            className="switch"
            checked={p.profile_to_cloud}
            onChange={(e) => save(api.shareProfile(e.target.checked))}
          />
        </label>
      </section>

      <section className="setting">
        <h4>Collections that stay on this computer</h4>
        <p className="muted">
          Text from books in these collections is never sent to a cloud AI or an image service. They need an AI on this computer for new
          lessons, answers and pictures. What was already made stays.
        </p>
        {p.collections.length === 0 && <p>You have no collections yet. Add a book to one from its page in the library.</p>}
        {p.collections.map((c) => (
          <label className="switch-row kept-row" key={c.name}>
            <span>
              <strong>{c.name}</strong>
              <span className="muted">{count(c.books, "book")}</span>
            </span>
            <input
              type="checkbox"
              role="switch"
              className="switch"
              aria-label={`Keep ${c.name} on this computer`}
              checked={c.kept_here}
              onChange={(e) => save(api.keepHere(c.name, e.target.checked))}
            />
          </label>
        ))}
      </section>

      <section className="setting">
        <h4 ref={list} tabIndex={-1}>What left this computer</h4>
        <p className="muted">
          Each request the app made, newest first, up to 200. It says where it went and what for, not the words. Requests from before this
          version aren't listed.
        </p>
        {p.sent.length === 0 ? (
          <p>Nothing is listed.</p>
        ) : (
          <>
            <ul className="sent-list" tabIndex={0} aria-label="Requests that left this computer">
              {grouped(p.sent).map((s, i) => (
                <li key={i}>
                  <span>
                    {SENT[s.what] ?? s.what}
                    <span className="muted">
                      {s.to}
                      {s.titles.length > 0 && `, about ${s.titles.join(", ")}`}
                      {s.chars > 0 && `, ${s.chars.toLocaleString()} characters`}
                    </span>
                  </span>
                  <span className="muted">
                    {s.times > 1 && `${s.times} times, last `}
                    {when(s.at)}
                  </span>
                </li>
              ))}
            </ul>
            <AskFirst
              label="Clear this list"
              ask="This empties the list. It doesn't take back anything that was sent."
              yes="Clear list"
              onYes={() => save(api.clearSent(), "The list is empty.").then(() => list.current?.focus())}
            />
          </>
        )}
      </section>

      <section className="setting">
        <h4>What is stored here</h4>
        <p>
          The app encrypts your library on this disk: books, recordings, drawings and pictures, and the database with your lessons, notes, answers
          and profile. Backups are encrypted too. The key is in your {SYSTEM_KEYCHAIN}. Without it nobody can open the library, and neither can you.
        </p>
        <OlderFilesSection />
        <p className="muted">
          Not encrypted: downloaded AI models, and a library copy, a part of a lesson or an audiobook you save as files. While the system's
          voice records, a book's audio is compressed or saved, or Codex draws, working files are in your temporary folder, and the app deletes them after. Codex also keeps its own
          copy of each drawing in its folder, and the app leaves that one alone. A deleted file can stay
          readable in free space, in {DISK_COPIES} and in disk snapshots. {DISK_LOCK} covers the whole disk.
        </p>
        <p>
          On test versions, the app also counts on this computer: the {COMPUTER}'s chip and memory, library size on disk, peak engine memory,
          seconds to the first lesson of a book, seconds to switch into and out of a book's look, AI p50 and p95 times, failed AI calls and
          estimated cloud cost per kind of work. These go only into a report you save yourself.
        </p>
        <p>The app has no account and sends no usage statistics or crash reports.</p>
        <button className="btn ghost" onClick={onStorage}>See what uses space</button>
      </section>

      <section className="setting">
        <h4>Learning history</h4>
        <p className="muted">
          Quiz answers, checks, your explanations, review questions, learning study answers and what the app noticed about you. Books, lessons, notes, highlights, paths,
          questions you asked and which concepts you have read stay.
        </p>
        <AskFirst
          label={<><Trash2 size={13} aria-hidden /> Delete my learning history</>}
          ask="This can't be undone. Backups and libraries kept from before a restore still hold it. So does the copy the app makes before an update, until you clear it in Storage."
          yes="Delete history"
          onYes={() =>
            api.deleteLearningHistory().then(
              () => (window.dispatchEvent(new Event("history-deleted")), setStatus("Your learning history was deleted.")),
              (e) => setStatus(errorText(e)),
            )
          }
        />
      </section>
      <p role="status">{status}</p>
    </>
  );
}

/** Says which books a cloud AI won't see here, so a short result isn't a riddle. */
export function KeptBack() {
  const [kept, setKept] = useState<string[]>([]);
  useEffect(() => {
    const load = () => void api.keptBack().then(setKept, () => {});
    load();
    window.addEventListener("settings-closed", load);
    return () => window.removeEventListener("settings-closed", load);
  }, []);
  if (!kept.length) return null;
  return (
    <p className="muted small">
      Left out, because they stay on this computer: {kept.join(", ")}. Change it in Settings, Privacy.
    </p>
  );
}
