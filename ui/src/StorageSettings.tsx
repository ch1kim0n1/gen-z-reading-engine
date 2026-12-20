import { useCallback, useEffect, useState } from "react";
import { api, errorText, type SpaceKind } from "./api";
import { AskFirst } from "./Privacy";

const mib = 1024 * 1024;

export const size = (bytes: number) =>
  bytes >= 1024 * mib ? `${(bytes / 1024 / mib).toFixed(1)} GB` : bytes >= mib || !bytes ? `${Math.round(bytes / mib)} MB` : `${Math.ceil(bytes / 1024)} KB`;

const KINDS: Record<SpaceKind, [string, string]> = {
  books: ["Book files", "Protected. Only removing a book deletes its file."],
  pictures: ["Comics and pictures", "Protected. Delete one where it is shown."],
  recordings: ["Recordings", "Protected. Delete them in Voice and sound."],
  library: ["Library database", "Protected. Lessons, notes, highlights and progress."],
  models: ["Models and voices", "Remove one in Models. It can be downloaded again."],
  before_restore: ["Libraries set aside", "Remove them in Backups. A backup you checked but didn't restore goes when the app next starts."],
  version_before: ["The version before", "Kept after an update, so you can go back. The next update replaces it."],
  covers: ["Book covers", "Made again from your books when needed."],
  leftovers: ["Unfinished and unused files", "From an import or download that was cut off, files nothing in your library uses, and the copy from before an update."],
  other: ["Other", "Small files the app needs."],
};

export function StorageSettings({ reason, onGo }: { reason?: string; onGo: (tab: "voice" | "models" | "backups") => void }) {
  const [usage, setUsage] = useState<{ used: number; limit: number } | null>(null);
  const [space, setSpace] = useState<{ kind: SpaceKind; bytes: number }[]>([]);
  const [limit, setLimit] = useState(2048);
  const [message, setMessage] = useState("");
  const [busy, setBusy] = useState(false);
  const load = useCallback(() => api.spaceUsed().then(setSpace, (e) => setMessage(errorText(e))), []);
  useEffect(() => {
    void load();
    api.assetUsage().then((u) => (setUsage(u), setLimit(u.limit / mib)), (e) => setMessage(errorText(e)));
  }, [load]);
  const run = async (what: () => Promise<string>) => {
    setBusy(true);
    try {
      setMessage(await what());
    } catch (e) {
      setMessage(errorText(e));
    }
    setBusy(false);
  };
  const total = space.reduce((n, s) => n + s.bytes, 0);
  const of = (kind: SpaceKind) => space.find((s) => s.kind === kind)?.bytes ?? 0;
  const go = { recordings: "voice", models: "models", before_restore: "backups" } as const;
  const full = usage ? usage.used / usage.limit : 0;
  return (
    <>
      <h3>Storage</h3>
      {reason && <p className="problem" role="alert">{reason}</p>}
      <p className="sub">{total ? `${size(total)} in use on this disk. Nothing you made or added is deleted on its own.` : "Counting…"}</p>
      <section className="setting">
        <ul className="space-list">
          {space
            .filter((s) => s.bytes > 0)
            .sort((a, b) => b.bytes - a.bytes)
            .map(({ kind, bytes }) => (
              <li key={kind}>
                <span>
                  <strong>{KINDS[kind][0]}</strong>
                  <span className="muted">{KINDS[kind][1]}</span>
                </span>
                {kind in go && (
                  <button
                    className="btn ghost"
                    aria-label={`Manage ${KINDS[kind][0].toLowerCase()}`}
                    onClick={() => onGo(go[kind as keyof typeof go])}
                  >
                    Manage
                  </button>
                )}
                <span className="space-size">{size(bytes)}</span>
                <span className="space-bar" aria-hidden>
                  <span style={{ width: `${Math.max(1, (100 * bytes) / total)}%` }} />
                </span>
              </li>
            ))}
        </ul>
      </section>
      <section className="setting">
        <h4>Clear what can be made again</h4>
        <p className="muted">Book covers, and files older than a day that are unfinished or that nothing in your library uses. The copy of your notes and lessons from before the last update goes too: an older version of the app can then no longer open your library from it.</p>
        <AskFirst
          label="Clear covers and unused files"
          ask={`This frees up to ${size(of("covers") + of("leftovers"))}. Covers are drawn again from your books.`}
          yes="Clear"
          onYes={() => run(async () => {
            await api.clearRemade();
            await load();
            return "Cleared.";
          })}
        />
      </section>
      <section className="setting">
        <h4>Limit for book files</h4>
        {usage && <p>{size(usage.used)} of {size(usage.limit)} used. Recordings have their own limit in Voice and sound.</p>}
        {full >= 1 ? (
          <p className="problem" role="alert">Your books have reached the limit. They stay in place. Raise the limit or remove a book to import more.</p>
        ) : full >= 0.9 ? (
          <p className="problem" role="alert">Your books are close to the limit. An import that doesn't fit will be refused. Raise the limit or remove a book.</p>
        ) : null}
        <label>
          Limit in MB
          <input type="number" min={1} max={102400} step={1} value={limit} onChange={(e) => setLimit(Number(e.target.value))} />
        </label>
        <button
          className="btn primary"
          disabled={busy || !Number.isInteger(limit) || limit < 1 || limit > 102400}
          onClick={() => run(async () => {
            setUsage(await api.setAssetQuota(limit * mib));
            return "Limit saved.";
          })}
        >
          Save limit
        </button>
      </section>
      <p role="status">{message}</p>
    </>
  );
}
