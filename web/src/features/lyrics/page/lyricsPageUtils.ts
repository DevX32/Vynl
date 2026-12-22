export function readAutoScroll(): boolean {
  if (typeof localStorage === "undefined") return true;
  return localStorage.getItem("vynl.autoscroll") !== "false";
}

export function writeAutoScroll(value: boolean): void {
  localStorage.setItem("vynl.autoscroll", String(value));
}

export function readRomanization(): boolean {
  if (typeof localStorage === "undefined") return true;
  return localStorage.getItem("vynl.lyrics.romanization") !== "false";
}

export function writeRomanization(value: boolean): void {
  localStorage.setItem("vynl.lyrics.romanization", String(value));
}

export function readTranslation(): boolean {
  if (typeof localStorage === "undefined") return false;
  return localStorage.getItem("vynl.lyrics.translation") === "true";
}

export function writeTranslation(value: boolean): void {
  localStorage.setItem("vynl.lyrics.translation", String(value));
}

export function prefersReducedMotion(): boolean {
  return typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
}

export function targetScrollTop(
  container: HTMLDivElement | undefined,
  lineEls: HTMLElement[],
  index: number,
): number | null {
  const c = container;
  const el = lineEls[index];
  if (!c || !el) return null;
  const cRect = c.getBoundingClientRect();
  const eRect = el.getBoundingClientRect();
  const current = c.scrollTop;
  const center = eRect.top - cRect.top + current + eRect.height / 2;
  const height = el.offsetHeight;
  const offset = center - height / 2;
  const topPad = 84;
  const target = offset - topPad - Math.max(0, (c.clientHeight - height) * 0.18);
  const max = Math.max(0, c.scrollHeight - c.clientHeight);
  return Math.max(0, Math.min(target, max));
}
