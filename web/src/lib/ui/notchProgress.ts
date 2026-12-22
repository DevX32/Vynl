import { writable } from "svelte/store";

export type NotchProgress = {
  active: boolean;
  mode: "add" | "download" | "import";
  done: number;
  total: number;
  hidden: boolean;
};

const initial: NotchProgress = {
  active: false,
  mode: "add",
  done: 0,
  total: 0,
  hidden: false,
};
export const notchProgress = writable<NotchProgress>(initial);

export function setNotchProgress(p: Partial<NotchProgress>) {
  notchProgress.update((s) => ({
    ...s,
    ...p,
    hidden: p.active === true ? false : (p.hidden ?? s.hidden),
  }));
}
export function hideNotchProgress() {
  notchProgress.update((s) => ({ ...s, hidden: true }));
}
export function showNotchProgress() {
  notchProgress.update((s) => ({ ...s, hidden: false }));
}
export function clearNotchProgress() {
  notchProgress.set(initial);
}
