import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { errorText } from "./api";

type Usage = { used: number; limit: number };
const mib = 1024 * 1024;

export function StorageSettings() {
  const [usage, setUsage] = useState<Usage | null>(null);
  const [limit, setLimit] = useState(2048);
  const [message, setMessage] = useState("");
  const [confirm, setConfirm] = useState(false);
  const [busy, setBusy] = useState(false);
  useEffect(() => { invoke<Usage>("asset_usage").then(u => {setUsage(u); setLimit(u.limit / mib);}, e => setMessage(errorText(e))); }, []);
  async function save() {
    setBusy(true);
    try {
      const u = await invoke<Usage>("set_asset_quota", {limit: Math.round(limit * mib)});
      setUsage(u);
      setMessage("Storage limit saved.");
    } catch (e) { setMessage(errorText(e)); }
    finally { setBusy(false); }
  }
  return <><h3>Storage</h3><section className="setting">
    <p>The limit applies to imported book files. Recordings, drawings, models and backups use additional space.</p>
    {usage && <p>{(usage.used / mib).toFixed(1)} MiB used of {(usage.limit / mib).toFixed(1)} MiB.</p>}
    {usage && usage.used >= usage.limit && <p role="alert">Your books have reached the limit. They stay in place. Raise the limit or remove a book to import more.</p>}
    <label>Book file limit in MiB <input type="number" min={1} max={102400} step={1} value={limit} onChange={e => setLimit(Number(e.target.value))} /></label>
    <button className="btn primary" disabled={busy || !Number.isInteger(limit) || limit < 1 || limit > 102400} onClick={save}>Save limit</button>
    <p role="status">{message}</p>
    <h4>Cached book covers</h4>
    <p>Remove generated cover thumbnails to free space. They are made again from available book files.</p>
    {!confirm ? <button className="btn ghost" disabled={busy} onClick={() => setConfirm(true)}>Clear cached covers</button> : <div className="row">
      <button className="btn ghost" disabled={busy} onClick={() => { setBusy(true); invoke<number>("clear_cached_covers").then(n => setMessage(`Removed ${n} cached covers.`), e => setMessage(errorText(e))).finally(() => {setBusy(false); setConfirm(false);}); }}>Confirm clear</button>
      <button className="btn ghost" disabled={busy} onClick={() => setConfirm(false)}>Cancel</button>
    </div>}
  </section></>;
}
