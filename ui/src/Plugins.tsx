import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { errorText } from "./api";

type Plugin = { id: string; name: string; enabled: boolean };

export function Plugins() {
  const [list, setList] = useState<Plugin[]>([]);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState("");
  const [text, setText] = useState("");
  const [result, setResult] = useState("");
  const [removing, setRemoving] = useState("");
  useEffect(() => { invoke<Plugin[]>("installed_plugins").then(setList, e => setProblem(errorText(e))); }, []);
  async function act(command: string, args = {}) {
    setBusy(true);
    setRemoving("");
    setProblem("");
    setResult("");
    try {
      if (command === "run_plugin") setResult(await invoke<string>(command, args) || "(Empty result)");
      else setList(await invoke<Plugin[]>(command, args));
    } catch (e) { setProblem(errorText(e)); }
    finally { setBusy(false); }
  }
  return <>
    <h3>Plugins</h3>
    <p className="sub">Install a WebAssembly text plugin from a source you trust. Plugins run locally without access to files, accounts or the network.</p>
    <section className="setting">
      <button className="btn primary" disabled={busy} onClick={() => act("install_plugin")}>Install .wasm file</button>
      {list.length > 0 && <label className="plugin-input">Text to share for one run (up to 8 KiB)
        <textarea rows={4} value={text} disabled={busy} onChange={e => {setText(e.target.value); setResult("");}} />
      </label>}
      {problem && <p role="alert" className="problem">{problem}</p>}
      {result && <div role="status"><strong>Plugin output</strong><p className="plugin-output">{result}</p></div>}
    </section>
    {list.map(p => <section key={p.id} className="setting">
      <strong className="copy-path"><bdi>{p.name}</bdi></strong>
      <p className="muted copy-path">SHA-256 {p.id}</p>
      <div className="row">
        <button className="btn ghost" disabled={busy} onClick={() => act("change_plugin", {id:p.id, enabled:!p.enabled})}>{p.enabled ? "Disable" : "Enable"}</button>
        {p.enabled && <button className="btn primary" disabled={busy || !text} onClick={() => act("run_plugin", {id:p.id, text, allow:true})}>Share text and run once</button>}
        {removing === p.id ? <>
          <button className="btn ghost danger" disabled={busy} onClick={() => act("change_plugin", {id:p.id, enabled:null})}>Confirm uninstall</button>
          <button className="btn ghost" onClick={() => setRemoving("")}>Cancel</button>
        </> : <button className="btn ghost" disabled={busy} onClick={() => setRemoving(p.id)}>Uninstall</button>}
      </div>
    </section>)}
  </>;
}
