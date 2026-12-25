// Files an older version left unencrypted (ADR 0018): the notice that asks once, and the
// section on the Privacy page that shows how far it is.
import { useCallback, useEffect, useState } from "react";
import * as Dialog from "@radix-ui/react-dialog";
import { Lock } from "lucide-react";
import { api, errorText, type KeptLibrary, type OlderFiles } from "./api";
import { count, size } from "./Copy";
import { useFocusBack } from "./Comfort";
import { AskFirst } from "./Privacy";
import { DISK_COPIES, KEYCHAIN } from "./os";

const LOSS = `If this computer's ${KEYCHAIN} is lost, these files are lost with it, as your lessons and notes already are. A library copy, saved somewhere safe, can be opened again.`;

/** Asks once. Escape and a click outside do nothing: both answers are one press away. */
export function OlderFilesNotice({ onCopy, fail }: { onCopy: () => void; fail: (e: unknown) => void }) {
  const focusBack = useFocusBack();
  const [left, setLeft] = useState(0);
  const load = useCallback(() => void api.olderFiles().then((f) => setLeft(f.ask ? f.left : 0), () => {}), []);
  useEffect(() => {
    load();
    // Back from saving a copy, the question is still open.
    window.addEventListener("settings-closed", load);
    return () => window.removeEventListener("settings-closed", load);
  }, [load]);
  if (!left) return null;
  const answer = (work: () => Promise<unknown>) => (setLeft(0), void work().catch(fail));
  const stay = (e: Event) => e.preventDefault();
  return (
    <Dialog.Root open>
      <Dialog.Portal>
        <Dialog.Overlay className="overlay">
          <Dialog.Content className="modal" onCloseAutoFocus={focusBack} onEscapeKeyDown={stay} onPointerDownOutside={stay} onInteractOutside={stay}>
            <Dialog.Title asChild>
              <h2>Encrypt your book files</h2>
            </Dialog.Title>
            <Dialog.Description className="sub">
              This version keeps books, recordings and drawings encrypted. {count(left, "file")} from before {left === 1 ? "is" : "are"} not encrypted yet.
            </Dialog.Description>
            <p>{LOSS}</p>
            <p>The app encrypts them in the background, and you can go on reading. It checks each one before it deletes the old file.</p>
            <p className="muted">Nothing is sent anywhere. {DISK_COPIES} and other copies of this disk keep the old files. If you choose Later, the button is in Settings, Privacy.</p>
            <div className="modal-actions">
              <button className="btn ghost" onClick={() => (setLeft(0), onCopy())}>Save a library copy first</button>
              <button className="btn ghost" onClick={() => answer(api.encryptLater)}>Later</button>
              <button className="btn primary" autoFocus onClick={() => answer(api.encryptOlderFiles)}>Continue</button>
            </div>
          </Dialog.Content>
        </Dialog.Overlay>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

/** On the Privacy page: what is still unencrypted, and why. Nothing when all is done. */
export function OlderFilesSection() {
  const [files, setFiles] = useState<OlderFiles | null>(null);
  const [kept, setKept] = useState<KeptLibrary[]>([]);
  const [said, setSaid] = useState("");
  const load = useCallback(() => api.olderFiles().then(setFiles, (e) => setSaid(errorText(e))), []);
  useEffect(() => {
    void load();
    void api.backups().then((b) => setKept(b.kept.filter((k) => k.plain)), (e) => setSaid(errorText(e)));
  }, [load]);
  const running = files?.running ?? false;
  useEffect(() => {
    if (!running) return;
    const t = setInterval(load, 1000);
    return () => clearInterval(t);
  }, [running, load]);
  if (!files) return said ? <p className="problem" role="alert">{said}</p> : null;
  const { left, damaged, problem, unused, unread } = files;
  const waiting = left - damaged.length;
  return (
    <>
      {left > 0 && (
        <div className="older-files">
          <p role="status">
            {running
              ? `Encrypting. ${count(waiting, "file")} to go.`
              : waiting > 0
                ? `${count(waiting, "file")} from an older version ${waiting === 1 ? "is" : "are"} not encrypted yet.`
                : ""}
          </p>
          {problem && <p className="problem" role="alert">{problem}</p>}
          {!running && waiting > 0 && (
            <>
              <p className="muted">{LOSS}</p>
              <button className="btn" onClick={() => api.encryptOlderFiles().then(setFiles, (e) => setSaid(errorText(e)))}>
                <Lock size={13} aria-hidden /> Encrypt {waiting === 1 ? "it" : "them"} now
              </button>
            </>
          )}
          {damaged.length > 0 && (
            <>
              <p>These files are damaged, so they stay as they are, unencrypted. For a book, add the same file again. With backups on, use Repair in Backups.</p>
              <ul className="copy-list">{damaged.map((d, i) => <li key={i}>{d}</li>)}</ul>
            </>
          )}
        </div>
      )}
      {unused > 0 && unread && (
        <p>{count(unused, "older file")} on this disk {unused === 1 ? "is" : "are"} not encrypted. The app can't tell what {unused === 1 ? "it belongs" : "they belong"} to, because an entry in your library can't be read.</p>
      )}
      {unused > 0 && !unread && (
        <p>{count(unused, "older file")} on this disk {unused === 1 ? "belongs" : "belong"} to nothing in your library and {unused === 1 ? "is" : "are"} not encrypted. You can clear {unused === 1 ? "it" : "them"} in Storage.</p>
      )}
      {kept.map((k) => (
        <div key={k.name} className="older-files">
          <p>
            The library set aside on {new Date(k.at * 1000).toLocaleDateString(undefined, { dateStyle: "medium" })} ({size(k.bytes)}) has files that are not
            encrypted. They can be encrypted after you go back to it in Backups.
          </p>
          <AskFirst
            label="Delete this library"
            ask="This deletes the library that was set aside, with its books, notes and lessons. It can't be undone. Your library of now stays."
            yes="Delete for good"
            onYes={() => void api.deleteKeptLibrary(k.name).then((b) => setKept(b.kept.filter((x) => x.plain)), (e) => setSaid(errorText(e)))}
          />
        </div>
      ))}
      {said && <p className="problem" role="alert">{said}</p>}
    </>
  );
}
