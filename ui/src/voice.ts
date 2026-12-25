// Voice: read aloud with the system's voices or a downloaded voice model, and
// answer by voice with a downloaded speech-to-text model. All of it runs locally.
// ponytail: kept in localStorage per device; move to the settings store when accounts arrive.

import { api } from "./api";
import { WINDOWS } from "./os";

// Windows starts looking for its voices when it is first asked, and says none until then.
if (WINDOWS) speechSynthesis.getVoices();

export type VoicePrefs = {
  listen: boolean;
  /** System voice URI, used when `engine` is empty. */
  voice: string;
  rate: number;
  /** Installed text-to-speech model id; empty uses the system voices. */
  engine: string;
  /** Installed speech-to-text model id; empty turns answering by voice off. */
  stt: string;
};

const KEY = "voice";
export const voicePrefs = (): VoicePrefs => ({
  listen: true,
  voice: "",
  rate: 1,
  engine: "",
  stt: "",
  ...JSON.parse(localStorage.getItem(KEY) ?? "{}"),
});
export const saveVoicePrefs = (p: VoicePrefs) => localStorage.setItem(KEY, JSON.stringify(p));

/** Voices that run on this device, English first. */
export const localVoices = () =>
  speechSynthesis
    .getVoices()
    .filter((v) => v.localService)
    .sort((a, b) => Number(b.lang.startsWith("en")) - Number(a.lang.startsWith("en")));

/** An utterance in the chosen system voice and speed. */
export function utterance(text: string, p = voicePrefs()) {
  const u = new SpeechSynthesisUtterance(text);
  const v = localVoices().find((x) => x.voiceURI === p.voice);
  if (v) u.voice = v;
  u.rate = p.rate;
  return u;
}

/**
 * Read `texts` in order with the chosen voice. Calls `onPart(i)` as each one
 * starts and `onEnd(error?)` once at the end. Returns a function that stops it.
 */
export function say(
  texts: string[],
  onPart: (i: number) => void,
  onEnd: (error?: unknown) => void,
  p = voicePrefs(),
): () => void {
  if (!p.engine) {
    speechSynthesis.cancel();
    texts.forEach((t, i) => {
      const u = utterance(t, p);
      u.onstart = () => onPart(i);
      if (i === texts.length - 1) {
        u.onend = () => onEnd();
        // cancel() reports "interrupted" or "canceled": that is a stop, not a failure.
        u.onerror = (e) => e.error !== "interrupted" && e.error !== "canceled" && onEnd(e.error);
      }
      speechSynthesis.speak(u);
    });
    return () => speechSynthesis.cancel();
  }
  let stopped = false;
  let wake = () => {};
  const audio = new Audio();
  const clip = (i: number): Promise<string> =>
    i < texts.length && texts[i].trim() ? api.speak(p.engine, texts[i], p.rate) : Promise.resolve("");
  (async () => {
    // The next part is synthesized while the current one plays.
    let next = clip(0);
    for (let i = 0; i < texts.length && !stopped; i++) {
      const url = await next;
      next = clip(i + 1);
      next.catch(() => {});
      if (stopped || !url) continue;
      onPart(i);
      audio.src = url;
      await new Promise<void>((done) => {
        wake = done;
        audio.onended = audio.onerror = () => done();
        audio.play().catch(() => done());
      });
    }
    onEnd();
  })().catch(onEnd);
  return () => {
    stopped = true;
    audio.pause();
    wake();
  };
}

/** Start recording the microphone; `stop()` resolves to text from the chosen speech model. */
export async function record(p = voicePrefs()) {
  const stream = await navigator.mediaDevices.getUserMedia({ audio: { channelCount: 1, echoCancellation: true } });
  // The browser resamples to 16 kHz, the rate the speech models take.
  const ctx = new AudioContext({ sampleRate: 16000 });
  const source = ctx.createMediaStreamSource(stream);
  // ponytail: ScriptProcessor is deprecated but everywhere; an AudioWorklet if it ever goes.
  const node = ctx.createScriptProcessor(4096, 1, 1);
  const chunks: Float32Array[] = [];
  node.onaudioprocess = (e) => chunks.push(new Float32Array(e.inputBuffer.getChannelData(0)));
  source.connect(node);
  node.connect(ctx.destination);
  const end = () => {
    node.disconnect();
    source.disconnect();
    stream.getTracks().forEach((t) => t.stop());
    ctx.close();
  };
  return {
    cancel: end,
    stop: async () => {
      end();
      const samples = chunks.flatMap((c) => Array.from(c));
      return samples.length ? api.transcribe(p.stt, samples) : "";
    },
  };
}
