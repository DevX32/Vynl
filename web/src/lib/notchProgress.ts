import { writable } from "svelte/store";

export type NotchProgress = {
  active: boolean;
  mode: "add" | "download";
  done: number;
  total: number;
};

const initial: NotchProgress = { active: false, mode: "add", done: 0, total: 0 };
export const notchProgress = writable<NotchProgress>(initial);

export function setNotchProgress(p: Partial<NotchProgress>) {
  notchProgress.update((s) => ({ ...s, ...p }));
}
export function clearNotchProgress() {
  notchProgress.set(initial);
}
