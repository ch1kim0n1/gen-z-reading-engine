// The narration player: one audio element for the whole app, so playback goes on
// while the learner moves between pages and comes back where it stopped.
import { useSyncExternalStore } from "react";
import { api, type Clip, type Narration } from "./api";
import { locate } from "./clips";
import { saveVoicePrefs, voicePrefs } from "./voice";

export type PlayerState = {
  n: Narration | null;
  clip: number;
  /** Seconds into the clip. */
  at: number;
  playing: boolean;
  rate: number;
};

let state: PlayerState = { n: null, clip: 0, at: 0, playing: false, rate: 1 };
let audio: HTMLAudioElement | null = null;
/** Which clip the audio element holds; empty when it must be loaded. */
let loaded = "";
let url = "";
/** Counts requests, so a slow load never plays over a newer choice. */
let turn = 0;
let saved = 0;
let onFail: (e: unknown) => void = () => {};
const files = new Map<string, Promise<ArrayBuffer>>();
const watchers = new Set<() => void>();

function set(patch: Partial<PlayerState>) {
  state = { ...state, ...patch };
  watchers.forEach((f) => f());
}

function remember() {
  saved = Date.now();
  if (state.n) api.saveNarrationPosition(state.n.id, state.clip, state.at).catch(onFail);
}

function fetchClip(c: Clip): Promise<ArrayBuffer> {
  let hit = files.get(c.digest);
  if (!hit) {
    hit = api.narrationAudio(c.digest);
    hit.catch(() => files.delete(c.digest));
    files.set(c.digest, hit);
    // The clip playing and the one after it are enough.
    if (files.size > 3) files.delete(files.keys().next().value!);
  }
  return hit;
}

function element(): HTMLAudioElement {
  if (audio) return audio;
  audio = new Audio();
  audio.ontimeupdate = () => {
    if (!audio || !state.playing || !loaded) return;
    set({ at: audio.currentTime });
    if (Date.now() - saved > 5000) remember();
  };
  audio.onended = () => {
    if (!state.n) return;
    if (state.clip + 1 < state.n.clips.length) start(state.clip + 1, 0);
    else {
      // The end: the next press of play begins again.
      set({ playing: false, clip: 0, at: 0 });
      loaded = "";
      remember();
    }
  };
  return audio;
}

async function start(clip: number, at: number) {
  const n = state.n;
  const c = n?.clips[clip];
  if (!n || !c) return;
  const mine = ++turn;
  // Reading aloud without saving uses the system's voice: never both at once.
  if ("speechSynthesis" in window) speechSynthesis.cancel();
  const el = element();
  if (loaded !== c.digest) {
    el.pause();
    // The old clip's last time update must not be taken for the new clip's.
    loaded = "";
  }
  set({ clip, at, playing: true });
  try {
    if (loaded !== c.digest) {
      const bytes = await fetchClip(c);
      if (mine !== turn) return;
      URL.revokeObjectURL(url);
      url = URL.createObjectURL(new Blob([bytes], { type: "audio/wav" }));
      el.src = url;
      loaded = c.digest;
    }
    el.currentTime = at;
    el.playbackRate = state.rate;
    await el.play();
    if (mine !== turn) return;
    remember();
    if (n.clips[clip + 1]) fetchClip(n.clips[clip + 1]).catch(() => {});
  } catch (e) {
    if (mine !== turn) return;
    set({ playing: false });
    onFail(e);
  }
}

export const player = {
  /** Where problems go: the app's error toast. */
  onFail: (f: (e: unknown) => void) => {
    onFail = f;
  },
  /** Put a narration in the player at its saved place, paused. */
  load(n: Narration) {
    turn++;
    audio?.pause();
    loaded = "";
    set({ n, clip: n.clip, at: n.seconds, playing: false, rate: voicePrefs().rate });
  },
  holds: (id: string) => state.n?.id === id,
  /** A removed book takes its audio with it. */
  forgetBook(bookId: string) {
    if (state.n?.book_id === bookId) player.close();
  },
  /** The same narration with fresh facts, such as a lesson that changed. */
  refresh(n: Narration) {
    if (state.n?.id === n.id && state.n.stale !== n.stale) set({ n });
  },
  play(clip = state.clip, at = clip === state.clip ? state.at : 0) {
    start(clip, at);
  },
  pause() {
    turn++;
    audio?.pause();
    set({ playing: false });
    remember();
  },
  /** Move to a point in the whole narration, playing or not. */
  seek(ms: number) {
    if (!state.n) return;
    const to = locate(state.n.clips, ms);
    if (state.playing) start(to.clip, to.at);
    else {
      set(to);
      remember();
    }
  },
  rate(rate: number) {
    if (audio) audio.playbackRate = rate;
    saveVoicePrefs({ ...voicePrefs(), rate });
    set({ rate });
  },
  close() {
    turn++;
    audio?.pause();
    loaded = "";
    set({ n: null, playing: false, clip: 0, at: 0 });
    api.saveNarrationPosition(null, 0, 0).catch(onFail);
  },
};

/** What the narration of this lesson is reading, as "part/item/playing". A
    string, so the lesson renders again only when the line changes. */
export const useSpoken = (lesson: (n: Narration) => boolean) =>
  useSyncExternalStore(
    (f) => (watchers.add(f), () => watchers.delete(f)),
    () => {
      const { n, clip, at, playing } = state;
      const c = n && !n.stale && lesson(n) && (playing || clip > 0 || at > 0) ? n.clips[clip] : null;
      return c && c.part !== null ? `${c.part}/${c.item ?? ""}/${playing}` : "";
    },
  );

export const usePlayerState = () =>
  useSyncExternalStore(
    (f) => (watchers.add(f), () => watchers.delete(f)),
    () => state,
  );
