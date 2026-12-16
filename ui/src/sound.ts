import done from "./assets/brand/done.wav";
import ready from "./assets/brand/ready.wav";
import saved from "./assets/brand/saved.wav";

/**
 * Three quiet sounds, each with one meaning (brand/README.md):
 * done = a concept is complete, ready = a long task finished, saved = something you made is kept.
 * On by default and quiet; Settings > Voice and sound turns them off.
 */
const FILES = { done, ready, saved };
const KEY = "sounds";

export const soundsOn = () => localStorage.getItem(KEY) !== "off";
export const setSoundsOn = (on: boolean) => localStorage.setItem(KEY, on ? "on" : "off");

export function play(name: keyof typeof FILES) {
  if (!soundsOn()) return;
  const a = new Audio(FILES[name]);
  a.volume = 0.45;
  a.play().catch(() => {});
}
