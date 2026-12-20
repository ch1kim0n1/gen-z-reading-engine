// Services outside this computer (ADR 0009): the ask before anything is sent,
// and the switches in Settings.
import { ExternalLink, Globe } from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import { api, type OutsideService } from "./api";
import { ChannelChoice } from "./Updates";

const SERVICES: Record<OutsideService, { name: string; sends: string }> = {
  arxiv: {
    name: "arXiv",
    sends: "The words you type in the paper search, or a paper's number. Papers you add are downloaded from arxiv.org.",
  },
  open_library: {
    name: "Open Library",
    sends: "The words you search for when looking for books on a topic, and the numbers of the covers shown. Some covers come from the Internet Archive, which runs Open Library.",
  },
  youtube: {
    name: "YouTube",
    sends: "The words you search for, the videos you look at, and your YouTube key if you add one. A video plays from YouTube only after you press Play.",
  },
  github: {
    name: "Check for new versions",
    sends: "A question to GitHub for the list of this app's versions, when the app starts and every 6 hours. GitHub sees your internet address, as any website does. Nothing is downloaded or installed until you ask for it.",
  },
};

export function useOutside(fail: (e: unknown) => void) {
  const [on, setOn] = useState<OutsideService[] | null>(null);
  useEffect(() => {
    api.outsideAccess().then(setOn, fail);
  }, [fail]);
  const allow = (service: OutsideService, allowed: boolean) =>
    api.allowOutside(service, allowed).then((now) => {
      setOn(now);
      if (service === "github") window.dispatchEvent(new Event("updates-changed"));
    }, fail);
  return [on, allow] as const;
}

/** Shows its children once the service is on; until then, asks. */
export function OutsideGate({
  service,
  fail,
  children,
}: {
  service: OutsideService;
  fail: (e: unknown) => void;
  children: ReactNode;
}) {
  const [on, allow] = useOutside(fail);
  if (!on) return null;
  if (on.includes(service)) return <>{children}</>;
  const { name, sends } = SERVICES[service];
  return (
    <section className="card outside-ask" aria-label={`Turn on ${name}`}>
      <Globe size={20} aria-hidden />
      <div>
        <h3>{name} is off</h3>
        <p>What is sent: {sends}</p>
        <p className="muted small">
          Never sent: your books, notes, answers or name. {name} sees your internet address, as any website does. You can turn it off in
          Settings.
        </p>
        <button className="btn primary" onClick={() => allow(service, true)}>
          Turn on {name}
        </button>
      </div>
    </section>
  );
}

export function OutsideSettings({ fail }: { fail: (e: unknown) => void }) {
  const [on, allow] = useOutside(fail);
  if (!on) return null;
  return (
    <>
      <h3>Internet services</h3>
      <p className="sub">
        Only the check for new versions starts on. The others are off until you turn them on. Your books, notes and answers are never sent to
        any of them.
      </p>
      {(Object.keys(SERVICES) as OutsideService[]).map((s) => (
        <section className="setting" key={s}>
          <label className="switch-row">
            <span>
              <strong>{SERVICES[s].name}</strong>
              <span className="muted">What is sent: {SERVICES[s].sends}</span>
            </span>
            <input type="checkbox" role="switch" className="switch" checked={on.includes(s)} onChange={(e) => allow(s, e.target.checked)} />
          </label>
          {s === "github" && on.includes(s) && <ChannelChoice fail={fail} />}
        </section>
      ))}
    </>
  );
}

/** A catalog's own cover or thumbnail. Nothing is drawn in its place. */
export function OutsidePicture({ service, id, label }: { service: OutsideService; id: string; label: string }) {
  const [url, setUrl] = useState<string | null>(null);
  const [none, setNone] = useState(false);
  useEffect(() => {
    let made: string | null = null;
    let live = true;
    api.outsidePicture(service, id).then(
      (buf) => {
        if (!live) return;
        made = URL.createObjectURL(new Blob([buf]));
        setUrl(made);
      },
      () => live && setNone(true),
    );
    return () => {
      live = false;
      if (made) URL.revokeObjectURL(made);
    };
  }, [service, id]);
  return url ? <img className="outside-picture" src={url} alt={label} /> : <div className="outside-picture none">{none && "No picture"}</div>;
}

/** A public page, opened in the learner's own browser. */
export function PageLink({ url, children, fail }: { url: string; children: ReactNode; fail: (e: unknown) => void }) {
  return (
    <button className="badge link" title={url} onClick={() => api.openPage(url).catch(fail)}>
      <ExternalLink size={11} /> {children}
    </button>
  );
}
