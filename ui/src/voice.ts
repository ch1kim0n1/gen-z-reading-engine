// Voice preferences. Read aloud uses the system's built-in voices (local, no download).
// ponytail: kept in localStorage per device; move to the settings store when accounts arrive.

export type VoicePrefs = { listen: boolean; voice: string; rate: number };

const KEY = "voice";
export const voicePrefs = (): VoicePrefs => ({
  listen: true,
  voice: "",
  rate: 1,
  ...JSON.parse(localStorage.getItem(KEY) ?? "{}"),
});
export const saveVoicePrefs = (p: VoicePrefs) => localStorage.setItem(KEY, JSON.stringify(p));

/** Voices that run on this device, English first. */
export const localVoices = () =>
  speechSynthesis
    .getVoices()
    .filter((v) => v.localService)
    .sort((a, b) => Number(b.lang.startsWith("en")) - Number(a.lang.startsWith("en")));

/** An utterance in the chosen voice and speed. */
export function utterance(text: string, p = voicePrefs()) {
  const u = new SpeechSynthesisUtterance(text);
  const v = localVoices().find((x) => x.voiceURI === p.voice);
  if (v) u.voice = v;
  u.rate = p.rate;
  return u;
}
