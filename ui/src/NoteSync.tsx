import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { errorText } from "./api";

type Note = { anchor: number[]; book: string; id: string; label: string; text: string };

export function NoteSync() {
  const [notes, setNotes] = useState<Note[]>([]);
  const [index, setIndex] = useState(0);
  const [secret, setSecret] = useState("");
  const [show, setShow] = useState(false);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");
  const [versions, setVersions] = useState<string[]>([]);
  const note = notes[index];
  useEffect(() => { invoke<Note[]>("sync_notes").then(setNotes, e => setMessage(errorText(e))); }, []);
  async function run(action: () => Promise<void>) {
    setBusy(true);
    setMessage("");
    try { await action(); } catch (e) { setMessage(errorText(e)); }
    finally { setBusy(false); }
  }
  const reset = () => { setVersions([]); setMessage(""); };
  const keyReady = /^[a-f0-9]{64}$/i.test(secret);
  return <>
    <h3>Note sync</h3>
    <p className="sub">Sync one passage note at a time. Choose the same highlight on both computers, and one shared folder for each passage.</p>
    <section className="setting">
      {!note ? <p>Highlight a passage in a book to get started.</p> : <>
        <label>Passage
          <select disabled={busy} value={index} onChange={e => {setIndex(Number(e.target.value)); reset(); setSecret(""); setShow(false);}}>
            {notes.map((n, i) => <option key={i} value={i}>{n.label}</option>)}
          </select>
        </label>
        <strong>On this computer</strong>
        <p className="copy-path">{note.text || "(Empty note)"}</p>
        <p>Save the recovery key separately. Anyone with the key, matching passage and folder can read and add revisions. Closing this panel clears the key.</p>
        <label>Recovery key
          <input className="sync-key" type={show ? "text" : "password"} autoComplete="off" spellCheck={false} maxLength={64} value={secret} disabled={busy}
            onChange={e => {setSecret(e.target.value.trim()); reset();}} />
        </label>
        <div className="row">
          <button className="btn ghost" disabled={busy} aria-disabled={!!secret} onClick={() => secret || run(async () => {
            setSecret(await invoke<string>("sync_key")); setShow(true);
          })}>Create key</button>
          <button className="btn ghost" onClick={() => setShow(!show)}>{show ? "Hide key" : "Show key"}</button>
        </div>
        <p>Sync saves your current note encrypted and checks for other versions. Earlier versions stay in the folder, even if you delete the note here. No background transfers.</p>
        {!keyReady && <p className="muted small" id="sync-key-help">Create a recovery key or paste a 64-character key first. Then choose a shared folder to sync.</p>}
        <button className="btn primary" disabled={busy || !keyReady} aria-describedby={!keyReady ? "sync-key-help" : undefined} onClick={() => run(async () => {
          reset();
          const other = await invoke<string[] | null>("exchange_note", {book: note.book, id: note.id, anchor: note.anchor, expected: note.text, secret});
          if (other) {
            setVersions(other);
            setMessage(other.length ? "Choose a revision below or keep your current note. All versions stay in the folder." : "Synced. No other versions found.");
          }
        })}>Choose folder and sync</button>
      </>}
      <p role="status">{busy ? "Working…" : message}</p>
      {versions.map((text, i) => <section className="setting" key={i}>
        <p className="copy-path">{text || "(Empty note)"}</p>
        <button className="btn ghost" disabled={busy} onClick={() => run(async () => {
          await invoke("apply_note", {book: note.book, id: note.id, anchor: note.anchor, expected: note.text, text});
          setNotes(notes.map(n => n === note ? {...n, text} : n));
          setVersions([]);
          window.dispatchEvent(new Event("note-synced"));
          setMessage("Saved to this computer.");
        })}>Use this version</button>
      </section>)}
    </section>
  </>;
}
