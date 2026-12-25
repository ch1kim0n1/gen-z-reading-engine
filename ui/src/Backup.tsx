import { useEffect, useState } from "react";
import { DatabaseBackup, FolderOpen, History, Trash2, Wrench } from "lucide-react";
import { api, errorText, type Backups, type CheckedBackup } from "./api";
import { count, size } from "./Copy";
import { VersionBefore } from "./Updates";
import { COMPUTER, KEYCHAIN } from "./os";

const when = (date: string | number) => new Date(date).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });

type Busy = "view" | "folder" | "backup" | "check" | "restore" | "repair" | "other";

/** Daily encrypted backups, damaged files, and bringing a backup back. */
export function BackupSettings({ fail }: { fail: (e: unknown) => void }) {
  const [view, setView] = useState<Backups | null>(null);
  const [busy, setBusy] = useState<Busy | null>(null);
  const [problem, setProblem] = useState("");
  const [ready, setReady] = useState<CheckedBackup | null>(null);
  const [deleting, setDeleting] = useState<string | null>(null);

  useEffect(() => void api.backups().then(setView, fail), []); // eslint-disable-line react-hooks/exhaustive-deps

  const run = async (what: Busy, work: () => Promise<Backups | null | void>) => {
    setBusy(what);
    setProblem("");
    try {
      const next = await work();
      if (next) setView(next);
    } catch (e) {
      setProblem(errorText(e));
    } finally {
      setBusy(null);
    }
  };
  if (!view) return <p className="muted">Looking at your backups…</p>;

  const back = () => run("backup", api.backUpNow);
  const choose = async () => {
    let chosen = false;
    await run("folder", async () => {
      const next = await api.chooseBackupFolder();
      chosen = !!next;
      return next;
    });
    if (chosen) await back();
  };
  const check = (path?: string) =>
    run("check", async () => {
      if (ready) await api.forgetCheckedBackup(ready.stage).catch(() => {});
      setReady(null);
      setReady(await api.checkBackup(path));
    });
  const cancel = () =>
    run("other", async () => {
      await api.forgetCheckedBackup(ready!.stage);
      setReady(null);
    });
  const saved = view.damaged.filter((d) => d.saved).length;

  return (
    <>
      <h3>Backups</h3>
      <p className="sub">An encrypted copy of your whole library, made once a day while the app is open.</p>
      {problem && (
        <p className="problem" role="alert">
          {problem}
        </p>
      )}
      <section className="setting">
        <strong>Backup folder</strong>
        {view.folder ? (
          <>
            <p className="muted copy-path">{view.folder}</p>
            <p>
              {view.last ? `Last backup: ${when(view.last * 1000)}.` : "No backup yet."}
              {!view.there && " The folder isn't there now. Connect its disk, or choose another folder."}
            </p>
            {view.problem && (
              <p className="problem" role="alert">
                The last try did not work. {view.problem}
              </p>
            )}
          </>
        ) : (
          <p className="muted">Choose a folder to start. An external disk also helps when this {COMPUTER}'s disk fails.</p>
        )}
        <p className="muted">
          Backups open only on this {COMPUTER}, because their key is in its {KEYCHAIN}. If you lose this {COMPUTER} or its {KEYCHAIN}, they
          can't be opened. For another computer, use Library copy. The app keeps one backup for each of the last 7 days
          with a backup, so a book you remove stays in them until those days have passed.
        </p>
        <div className="row">
          {view.folder && (
            <button className="btn primary" disabled={!!busy || !view.there} onClick={back}>
              <DatabaseBackup size={15} /> {busy === "backup" ? "Backing up…" : "Back up now"}
            </button>
          )}
          <button className={`btn ${view.folder ? "ghost" : "primary"}`} disabled={!!busy} onClick={choose}>
            <FolderOpen size={15} /> {view.folder ? "Change folder" : "Choose a folder"}
          </button>
          {view.folder && (
            <button className="btn ghost" disabled={!!busy} onClick={() => run("other", api.stopBackups)}>
              Stop backups
            </button>
          )}
        </div>
      </section>

      {view.damaged.length > 0 && (
        <section className="setting">
          <strong>Damaged files</strong>
          <p>The last backup found files in your library that are missing or changed.</p>
          <ul className="copy-list">
            {view.damaged.map((d) => (
              <li key={d.place}>
                {d.what}. {d.saved ? "A good one is in your backups." : "There is no good one in your backups."}
              </li>
            ))}
          </ul>
          {saved > 0 && (
            <button className="btn primary" disabled={!!busy} onClick={() => run("repair", api.repairFiles)}>
              <Wrench size={15} /> {busy === "repair" ? "Repairing…" : `Repair ${count(saved, "file")}`}
            </button>
          )}
        </section>
      )}

      <section className="setting">
        <strong>Restore a backup</strong>
        <p className="muted">The app checks the backup first. Your library changes only after you confirm.</p>
        {view.backups.length > 0 && (
          <ul className="backup-list">
            {view.backups.map((b) => (
              <li key={b.path}>
                <span>
                  {b.made_at ? when(b.made_at) : b.name}
                  <span className="muted">{b.made_at ? count(b.books, "book") : "Can't be opened"}</span>
                </span>
                <button className="btn ghost" disabled={!!busy || !b.made_at} onClick={() => check(b.path)}>
                  <History size={14} /> Check<span className="sr-only"> the backup of {b.made_at ? when(b.made_at) : b.name}</span>
                </button>
              </li>
            ))}
          </ul>
        )}
        <button className="btn ghost" disabled={!!busy} onClick={() => check()}>
          <FolderOpen size={15} /> {busy === "check" ? "Checking the backup…" : "Choose a backup file"}
        </button>
        {ready && (
          <div role="status">
            <p>
              {ready.lost.length === 0
                ? `The backup of ${when(ready.made_at)} is whole and has ${count(ready.books.length, "book")}.`
                : `The backup of ${when(ready.made_at)} opens, but ${count(ready.lost.length, "file")} can't be brought back:`}
            </p>
            {ready.lost.length > 0 && (
              <ul className="copy-list">
                {ready.lost.map((l, i) => (
                  <li key={i}>{l}</li>
                ))}
              </ul>
            )}
            <p className="muted">
              The app starts again with this backup as your library. Your library of now is set aside, and you can go back
              to it here. Internet access, cloud permission and limits stay as they are now.
            </p>
            <div className="row">
              <button className="btn primary" disabled={!!busy} onClick={() => run("restore", () => api.restoreLibrary(ready.stage))}>
                {busy === "restore" ? "Restoring…" : "Restore and restart"}
              </button>
              <button className="btn ghost" disabled={!!busy} onClick={cancel}>
                Cancel
              </button>
            </div>
          </div>
        )}
      </section>

      <VersionBefore fail={fail} />

      {view.kept.length > 0 && (
        <section className="setting">
          <strong>Libraries set aside</strong>
          <p className="muted">
            Each restore keeps the library it replaced. An update keeps a copy from before it, until the next update. A library whose key was
            lost is kept here too, and opens only with that key.
          </p>
          <ul className="backup-list">
            {view.kept.map((k) => (
              <li key={k.name}>
                <span>
                  {when(k.at * 1000)}
                  <span className="muted">{size(k.bytes)}</span>
                </span>
                {deleting === k.name ? (
                  <span className="row">
                    <button
                      className="btn ghost danger"
                      disabled={!!busy}
                      onClick={() => run("other", () => api.deleteKeptLibrary(k.name).finally(() => setDeleting(null)))}
                    >
                      <Trash2 size={13} /> Delete for good
                    </button>
                    <button className="btn ghost" onClick={() => setDeleting(null)}>
                      Keep it
                    </button>
                  </span>
                ) : (
                  <span className="row">
                    <button className="btn ghost" disabled={!!busy} onClick={() => run("restore", () => api.restoreLibrary(k.name))}>
                      Go back and restart
                    </button>
                    <button className="btn ghost" disabled={!!busy} onClick={() => setDeleting(k.name)}>
                      Delete…
                    </button>
                  </span>
                )}
              </li>
            ))}
          </ul>
        </section>
      )}
    </>
  );
}
