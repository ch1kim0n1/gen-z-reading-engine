// The version mark, and the notice that a newer version is out (ADR 0016).
import { getVersion } from "@tauri-apps/api/app";
import { RefreshCw } from "lucide-react";
import { useReducedMotionConfig } from "motion/react";
import { useEffect, useState } from "react";
import { api, type Newer } from "./api";
import { Tip } from "./Tip";

const EVERY = 6 * 60 * 60 * 1000;

export function VersionMark() {
  const [version, setVersion] = useState("");
  useEffect(() => {
    getVersion().then(setVersion, () => {});
  }, []);
  return (
    <div className="version-mark">
      {version && (
        <span>
          <span className="sr-only">Version </span>
          {version}
        </span>
      )}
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
  return (
    <Tip text={`Version ${newer.version}. Opens the download page.`}>
      <button
        className="btn ghost update-notice"
        aria-label={`Update available: version ${newer.version}. Opens the download page in your browser.`}
        onClick={() => api.openPage(newer.url).catch(fail)}
      >
        <RefreshCw size={15} className={still ? "" : "turning"} aria-hidden />
        <span className="nav-label">Update available</span>
      </button>
    </Tip>
  );
}
