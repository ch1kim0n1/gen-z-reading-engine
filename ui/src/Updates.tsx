// The version mark, the notice that a newer version is out (ADR 0016), and
// installing it or going back (ADR 0020).
import * as Dialog from "@radix-ui/react-dialog";
import { getVersion } from "@tauri-apps/api/app";
import { RefreshCw } from "lucide-react";
import { useReducedMotionConfig } from "motion/react";
import { useEffect, useState } from "react";
import { api, errorText, type Newer, type UpdateView, type WhatsNew } from "./api";
import { useFocusBack } from "./Comfort";
import { guideSeen } from "./Guide";
import { COMPUTER, WINDOWS } from "./os";
import { AskFirst } from "./Privacy";
import { Tip } from "./Tip";

const EVERY = 6 * 60 * 60 * 1000;

export function VersionMark() {
  const [version, setVersion] = useState("");
  const [news, setNews] = useState<WhatsNew | null>(null);
  useEffect(() => {
    getVersion().then(setVersion, () => {});
  }, []);
  return (
    <div className="version-mark">
      {version && (
        <button type="button" title="What's new" onClick={() => api.releaseNotes().then(setNews, () => {})}>
          <span className="sr-only">What's new in version </span>
          {version}
        </button>
      )}
      {news && <News news={news} onClose={() => setNews(null)} />}
    </div>
  );
}

/** In the top bar, only while a newer version is out. */
export function UpdateNotice({ fail }: { fail: (e: unknown) => void }) {
  const [newer, setNewer] = useState<Newer | null>(null);
  useEffect(() => {
    let asked = 0;
    // No answer, for example offline, says nothing new: keep what is known.
    const check = () => {
      const mine = ++asked;
      api.newerVersion().then((n) => mine === asked && setNewer(n), () => {});
    };
    check();
    const timer = setInterval(check, EVERY);
    window.addEventListener("updates-changed", check);
    return () => {
      asked = -1;
      clearInterval(timer);
      window.removeEventListener("updates-changed", check);
    };
  }, []);
  return (
    <>
      {/* Always there, so a screen reader says it when the answer comes later. */}
      <span role="status" className="sr-only">
        {newer ? `Version ${newer.version} is available.` : ""}
      </span>
      {newer && <NoticeButton newer={newer} fail={fail} />}
    </>
  );
}

function NoticeButton({ newer, fail }: { newer: Newer; fail: (e: unknown) => void }) {
  const still = useReducedMotionConfig();
  const [asking, setAsking] = useState(false);
  const open = () => api.openPage(newer.url).catch(fail);
  const does = newer.installs ? "Asks before it installs." : "Opens the download page.";
  return (
    <>
      <Tip text={`Version ${newer.version}. ${does}`}>
        <button
          className="btn ghost update-notice"
          aria-label={`Update available: version ${newer.version}. ${newer.installs ? does : "Opens the download page in your browser."}`}
          onClick={() => (newer.installs ? setAsking(true) : open())}
        >
          <RefreshCw size={15} className={still ? "" : "turning"} aria-hidden />
          <span className="nav-label">Update available</span>
        </button>
      </Tip>
      {asking && <InstallDialog newer={newer} onPage={open} onClose={() => setAsking(false)} />}
    </>
  );
}

function InstallDialog({ newer, onPage, onClose }: { newer: Newer; onPage: () => void; onClose: () => void }) {
  const focusBack = useFocusBack();
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState("");
  // The app starts again when it worked, so there is only an answer when it did not.
  const install = () => {
    if (busy) return;
    setBusy(true);
    setProblem("");
    api.installUpdate(newer.version).catch((e) => {
      setProblem(errorText(e));
      setBusy(false);
    });
  };
  return (
    <Dialog.Root open onOpenChange={(o) => !o && !busy && onClose()}>
      <Dialog.Portal>
        <Dialog.Overlay className="overlay">
          <Dialog.Content onCloseAutoFocus={focusBack} className="modal update-dialog">
            <Dialog.Title>Update to version {newer.version}</Dialog.Title>
            <Dialog.Description>
              The app downloads the new version from GitHub, checks that it is really from this project, and starts again with it. GitHub
              sees your internet address, as any website does.
            </Dialog.Description>
            <p>
              A copy of your library is set aside first, and this version stays on your {COMPUTER}. You can go back in Settings, Backups.
              {!WINDOWS && " macOS may ask for your password once, so the new version can open your library."}
            </p>
            {problem && (
              <p className="problem" role="alert">
                {problem}
              </p>
            )}
            <p role="status" className="muted">
              {busy && "Downloading and checking. This can take a few minutes."}
            </p>
            <div className="row">
              {/* Not disabled: that would take the focus out of the dialog. */}
              <button className="btn primary" aria-disabled={busy} onClick={install}>
                {busy ? "Updating…" : "Update and restart"}
              </button>
              <button className="btn ghost" onClick={onPage}>
                Open the download page
              </button>
              <button className="btn ghost" disabled={busy} onClick={onClose}>
                Not now
              </button>
            </div>
            {newer.notes.length > 0 && <Notes notes={newer.notes} />}
          </Dialog.Content>
        </Dialog.Overlay>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

function Notes({ notes }: { notes: string[] }) {
  return (
    <section className="whats-new" aria-label="What's new">
      <h3>What's new</h3>
      <ul tabIndex={0} aria-label="Changes">
        {notes.map((n, i) => (
          <li key={i}>{n}</li>
        ))}
      </ul>
    </section>
  );
}

/** Once after the app changed version: what is new in it. Not on a new library, where the guide shows. */
export function WhatsNewDialog() {
  const [news, setNews] = useState<WhatsNew | null>(null);
  useEffect(() => {
    api.whatsNew().then((n) => n && (!n.first || guideSeen()) && setNews(n), () => {});
  }, []);
  return news && <News news={news} onClose={() => setNews(null)} />;
}

function News({ news, onClose }: { news: WhatsNew; onClose: () => void }) {
  const focusBack = useFocusBack();
  return (
    <Dialog.Root open onOpenChange={(o) => !o && onClose()}>
      <Dialog.Portal>
        <Dialog.Overlay className="overlay">
          <Dialog.Content onCloseAutoFocus={focusBack} className="modal update-dialog">
            <Dialog.Title>What's new in version {news.version}</Dialog.Title>
            <Dialog.Description className="sr-only">The changes in this version.</Dialog.Description>
            <ul className="whats-new" tabIndex={0} aria-label="Changes">
              {news.notes.map((n, i) => (
                <li key={i}>{n}</li>
              ))}
            </ul>
            <div className="row">
              <Dialog.Close className="btn primary">Got it</Dialog.Close>
            </div>
          </Dialog.Content>
        </Dialog.Overlay>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

function useUpdateView(fail: (e: unknown) => void) {
  const [view, setView] = useState<UpdateView | null>(null);
  useEffect(() => void api.updateView().then(setView, fail), [fail]);
  return [view, setView] as const;
}

const CHANNELS = [
  ["finished", "Finished versions"],
  ["test", "Finished and test versions"],
] as const;

/** In Settings, Internet, under the check for new versions. */
export function ChannelChoice({ fail }: { fail: (e: unknown) => void }) {
  const [view, setView] = useUpdateView(fail);
  if (!view) return null;
  const choose = (channel: UpdateView["channel"]) =>
    api.setUpdateChannel(channel).then((now) => {
      setView(now);
      window.dispatchEvent(new Event("updates-changed"));
    }, fail);
  return (
    <fieldset className="channel">
      <legend>Tell me about</legend>
      {CHANNELS.map(([id, name]) => (
        <label key={id}>
          <input type="radio" name="update-channel" checked={view.channel === id} onChange={() => choose(id)} /> {name}
        </label>
      ))}
      <p className="muted small">Test versions come earlier and can have more mistakes. The app never goes back to an older version by itself.</p>
    </fieldset>
  );
}

/** In Settings, Backups, after an update. */
export function VersionBefore({ fail }: { fail: (e: unknown) => void }) {
  const [view] = useUpdateView(fail);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState("");
  if (!view?.before) return null;
  const library = view.brings_library
    ? "It can't read your library of now. Your library from before the update comes back. What you added since is set aside here, for when you update again. Internet access, cloud AI and automatic backups will be off. Choose your AI and your backup folder again in Settings."
    : "Your library stays as it is now.";
  if (view.library_gone)
    return (
      <section className="setting">
        <strong>Version before</strong>
        <p className="muted">
          You can't go back to version {view.before}. It can't read your library of now, and the library from before the update isn't set aside any more.
        </p>
      </section>
    );
  const back = () => {
    setBusy(true);
    setProblem("");
    api.undoUpdate().catch((e) => {
      setProblem(errorText(e));
      setBusy(false);
    });
  };
  return (
    <section className="setting">
      <strong>Version before</strong>
      <p className="muted">
        Version {view.before} is kept until the next update, in case this one gives you trouble. {library}
      </p>
      {problem && (
        <p className="problem" role="alert">
          {problem}
        </p>
      )}
      <AskFirst
        label={busy ? "Going back…" : `Go back to ${view.before}…`}
        ask={`The app starts again as version ${view.before}${view.brings_library ? ", with the library from before the update" : ""}.`}
        yes="Go back and restart"
        disabled={busy}
        onYes={back}
      />
    </section>
  );
}
