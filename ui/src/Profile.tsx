import { useEffect, useState } from "react";
import { Trash2, X } from "lucide-react";
import { api, errorText, type PrivacyView, type Profile } from "./api";
import { AskFirst } from "./Privacy";

const LEVELS = [
  ["", "No preference"],
  ["new", "New to it"],
  ["some", "Some background"],
  ["expert", "Know it well"],
] as const;
const DEPTHS = [
  ["", "No preference"],
  ["brief", "Brief"],
  ["standard", "Standard"],
  ["deep", "Deep"],
] as const;
const STYLES = [
  ["", "No preference"],
  ["warm", "Warm"],
  ["direct", "Direct"],
  ["socratic", "Lead with questions"],
] as const;
const FORMATS = ["diagrams", "examples", "stories", "practice"];

function Choice({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: string;
  options: readonly (readonly [string, string])[];
  onChange: (v: string) => void;
}) {
  return (
    <label className="field">
      <span>{label}</span>
      <select value={value} onChange={(e) => onChange(e.target.value)}>
        {options.map(([v, l]) => (
          <option key={v} value={v}>
            {l}
          </option>
        ))}
      </select>
    </label>
  );
}

/** Settings > You: everything the app keeps about the learner, editable and deletable. */
export function ProfileSettings({ onPrivacy }: { onPrivacy: () => void }) {
  const [p, setP] = useState<Profile | null>(null);
  const [collections, setCollections] = useState<string[]>([]);
  const [status, setStatus] = useState<string | null>(null);
  const [privacy, setPrivacy] = useState<PrivacyView | null>(null);
  useEffect(() => {
    api.privacy().then(setPrivacy, () => {});
    api.getProfile().then(setP, (e) => setStatus(errorText(e)));
    api.books().then((bs) => setCollections([...new Set(bs.flatMap((b) => b.collections ?? []))].sort()), () => {});
  }, []);
  if (!p) return <p className="hint">{status ?? "Loading…"}</p>;
  const set = (patch: Partial<Profile>) => (setP({ ...p, ...patch }), setStatus(null));
  const save = (next: Profile = p) =>
    api.saveProfile({ ...next, onboarded: true }).then(
      (saved) => (setP(saved), setStatus("Saved. New lessons will use it.")),
      (e) => setStatus(errorText(e)),
    );
  const subject = (name: string) => p.subjects[name] ?? { goals: "", level: "", depth: "" };
  const setSubject = (name: string, patch: Partial<Profile["subjects"][string]>) => {
    const next = { ...subject(name), ...patch };
    const subjects = { ...p.subjects };
    if (!next.goals && !next.level && !next.depth) delete subjects[name];
    else subjects[name] = next;
    set({ subjects });
  };
  const o = p.observed;
  return (
    <>
      <h3>You and learning</h3>
      <p className="sub">
        All optional. Lessons adapt how they teach to this, never what the author says.
        {privacy && !privacy.cloud && " It stays on this computer."}
        {privacy?.cloud && privacy.profile_to_cloud && ` It is sent to ${privacy.cloud} with each lesson request, as you allowed in Privacy.`}
      </p>
      {privacy?.cloud && !privacy.profile_to_cloud && (
        <div className="note profile-kept">
          <p>
            Your AI runs at {privacy.cloud}, and this profile isn't sent there. New lessons are written without it until you allow that.
          </p>
          <button className="btn" onClick={onPrivacy}>Open Privacy</button>
        </div>
      )}
      <section className="setting">
        <label className="field">
          <span>What do you want from your reading?</span>
          <textarea
            rows={2}
            maxLength={500}
            value={p.goals}
            placeholder="For example: think more clearly about money decisions"
            onChange={(e) => set({ goals: e.target.value })}
          />
        </label>
        <div className="grid-2">
          <Choice label="How familiar are you with what you read?" value={p.level} options={LEVELS} onChange={(level) => set({ level })} />
          <Choice label="How deep should lessons go?" value={p.depth} options={DEPTHS} onChange={(depth) => set({ depth })} />
          <Choice label="Teaching voice" value={p.style} options={STYLES} onChange={(style) => set({ style })} />
          <label className="field">
            <span>Minutes for one lesson</span>
            <input
              type="number"
              min={0}
              max={600}
              value={p.minutes ?? ""}
              placeholder="Any"
              onChange={(e) => set({ minutes: e.target.value ? Math.min(600, Math.max(0, Number(e.target.value))) : null })}
            />
          </label>
        </div>
        <label className="field">
          <span>Your teacher, if you want a particular character (sent with your profile if you let a cloud AI have it)</span>
          <input
            maxLength={500}
            value={p.teacher}
            placeholder="For example: Ada, a patient engineer who likes dry jokes"
            onChange={(e) => set({ teacher: e.target.value })}
          />
        </label>
        <label className="field">
          <span>Interests, for examples made for you (comma separated)</span>
          <input
            maxLength={500}
            value={p.interests.join(", ")}
            placeholder="football, cooking, startups"
            onChange={(e) =>
              set({ interests: e.target.value.split(",").map((s) => s.trimStart()).filter((s, i, all) => s || i === all.length - 1).slice(0, 20) })
            }
          />
        </label>
        <fieldset className="field formats">
          <legend>You learn best with</legend>
          {FORMATS.map((f) => (
            <label key={f} className="check">
              <input
                type="checkbox"
                checked={p.formats.includes(f)}
                onChange={(e) => set({ formats: e.target.checked ? [...p.formats, f] : p.formats.filter((x) => x !== f) })}
              />{" "}
              {f}
            </label>
          ))}
        </fieldset>
      </section>

      {collections.length > 0 && (
        <section className="setting">
          <strong>By subject</strong>
          <p className="muted">A collection can have its own level, depth and goal. Empty means the same as above.</p>
          {collections.map((c) => (
            <details key={c} className="subject" open={!!p.subjects[c]}>
              <summary>
                {c}
                {p.subjects[c] && <span className="badge accent">Own settings</span>}
              </summary>
              <div className="grid-2">
                <Choice label="Familiarity" value={subject(c).level} options={LEVELS} onChange={(level) => setSubject(c, { level })} />
                <Choice label="Depth" value={subject(c).depth} options={DEPTHS} onChange={(depth) => setSubject(c, { depth })} />
              </div>
              <label className="field">
                <span>Goal for this subject</span>
                <input maxLength={500} value={subject(c).goals} onChange={(e) => setSubject(c, { goals: e.target.value })} />
              </label>
            </details>
          ))}
        </section>
      )}

      <section className="setting">
        <label className="switch-row">
          <span>
            <strong>Learn from what I do</strong>
            <span className="muted">
              Counts when you ask for simpler or deeper parts, ask questions or correct a claim, and keeps what a wrong quiz
              answer showed you misunderstood. Used only to adapt your lessons. Off forgets it all.
            </span>
          </span>
          <input type="checkbox" role="switch" className="switch" checked={p.observe} onChange={(e) => save({ ...p, observe: e.target.checked })} />
        </label>
        {p.observe && (
          <div className="observed">
            <p className="muted">
              Noticed so far: {o.simpler} simpler, {o.deeper} deeper, {o.questions} questions, {o.corrections} corrections.
            </p>
            {o.confusions.length > 0 && (
              <ul>
                {o.confusions.map((c, i) => (
                  <li key={i}>
                    <span>{c}</span>
                    <button
                      className="btn ghost icon-btn"
                      aria-label={`Forget: ${c}`}
                      onClick={() => save({ ...p, observed: { ...o, confusions: o.confusions.filter((_, j) => j !== i) } })}
                    >
                      <X size={13} />
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </div>
        )}
      </section>

      <section className="setting">
        <label className="switch-row">
          <span>
            <strong>Remind me to review</strong>
            <span className="muted">
              A system notification when questions you missed are due again, at most once a day and only while the app is
              open. Off by default.
            </span>
          </span>
          <input type="checkbox" role="switch" className="switch" checked={p.remind} onChange={(e) => save({ ...p, remind: e.target.checked })} />
        </label>
      </section>

      <section className="setting">
        <label className="switch-row">
          <span>
            <strong>Compare adaptive and standard lessons</strong>
            <span className="muted">
              About half of the concepts you start from now get the lesson anyone would get, without your profile, marked on
              the lesson. Checks written from the book then show which kind teaches you better, in Stats. Off by default.
              {privacy?.cloud && !privacy.profile_to_cloud && " It waits while your profile isn't sent to your AI."}
            </span>
          </span>
          <input type="checkbox" role="switch" className="switch" checked={p.compare} onChange={(e) => save({ ...p, compare: e.target.checked })} />
        </label>
      </section>

      <div className="row settings-actions">
        <button className="btn primary" onClick={() => save()}>
          Save
        </button>
        <AskFirst
          label={<><Trash2 size={13} aria-hidden /> Delete my profile</>}
          ask="This deletes everything on this page. Quiz answers and checks stay: delete those in Privacy."
          yes="Delete profile"
          onYes={() => api.deleteProfile().then((fresh) => (setP(fresh), setStatus("Your profile was deleted.")), (e) => setStatus(errorText(e)))}
        />
        {status && (
          <span className="muted" role="status">
            {status}
          </span>
        )}
      </div>
    </>
  );
}

/** A one-time, skippable invitation to set up the profile. */
export function OnboardingCard({ onSetUp }: { onSetUp: () => void }) {
  const [p, setP] = useState<Profile | null>(null);
  useEffect(() => void api.getProfile().then(setP, () => {}), []);
  if (!p || p.onboarded) return null;
  const skip = () => api.saveProfile({ ...p, onboarded: true }).then(setP, () => {});
  return (
    <div className="card onboarding" role="region" aria-label="Set up how you learn">
      <div>
        <strong>Make lessons fit you</strong>
        <p className="muted">Tell the app your goal, how deep to go and how you like to learn. Optional, and you can change it any time.</p>
      </div>
      <div className="row">
        <button className="btn" onClick={onSetUp}>
          Set up
        </button>
        <button className="btn ghost" onClick={skip}>
          Not now
        </button>
      </div>
    </div>
  );
}
