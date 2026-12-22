import { clampRatio, rimRatio } from "./mini-player-logic";

type SeekDeps = {
  getDuration: () => number;
  getTime: () => number;
  setTime: (v: number) => void;
  getMenuOpen: () => boolean;
  getSmoothTime: () => number;
  setSmoothTime: (v: number) => void;
  setPreviewTime: (v: number) => void;
  getPreviewTime: () => number;
  setSeeking: (v: boolean) => void;
  getSeeking: () => boolean;
  getRingAnim: () => number;
  setRingAnim: (v: number) => void;
  getSeekGuard: () => { target: number; until: number } | null;
  setSeekGuard: (v: { target: number; until: number } | null) => void;
  anchorSmooth: (value: number, now?: number) => void;
  sendSeek: (value: number) => void;
};

export function createSeekController(deps: SeekDeps) {
  let seekEnd: (() => void) | null = null;

  function stopRingAnim(): void {
    const id = deps.getRingAnim();
    if (id) cancelAnimationFrame(id);
    deps.setRingAnim(0);
  }

  function startEndAnim(from: number): void {
    const start = performance.now();
    const toFull = Math.max(0, deps.getDuration() - from) > 0.5 ? 180 : 0;
    const total = toFull + 500;
    const step = (now: number): void => {
      const duration = deps.getDuration();
      const elapsed = now - start;
      if (toFull > 0 && elapsed < toFull) {
        deps.setSmoothTime(from + (duration - from) * (elapsed / toFull));
      } else {
        const p = Math.min(1, (elapsed - toFull) / 500);
        const ease = 1 - Math.pow(1 - p, 3);
        deps.setSmoothTime(duration * (1 - ease));
      }
      if (elapsed < total) deps.setRingAnim(requestAnimationFrame(step));
      else {
        deps.setSmoothTime(0);
        deps.setRingAnim(0);
      }
    };
    deps.setRingAnim(requestAnimationFrame(step));
  }

  function commitSeek(value: number): void {
    if (!Number.isFinite(value)) return;
    stopRingAnim();
    const next = Math.min(deps.getDuration(), Math.max(0, value));
    const now = performance.now();
    deps.setTime(next);
    deps.setSeekGuard({ target: next, until: now + 1500 });
    deps.anchorSmooth(next, now);
    deps.sendSeek(next);
  }

  function onSeekKeyDown(e: KeyboardEvent): void {
    const duration = deps.getDuration();
    if (duration <= 0 || deps.getMenuOpen()) return;
    let next = deps.getTime();
    if (e.key === "ArrowRight") next += 5;
    else if (e.key === "ArrowLeft") next -= 5;
    else if (e.key === "PageUp") next += 15;
    else if (e.key === "PageDown") next -= 15;
    else if (e.key === "Home") next = 0;
    else if (e.key === "End") next = duration;
    else return;
    e.preventDefault();
    e.stopPropagation();
    commitSeek(next);
  }

  function beginSeek(e: PointerEvent, el: SVGGraphicsElement): void {
    if (deps.getDuration() <= 0 || deps.getMenuOpen()) return;
    deps.setSeeking(true);
    try {
      el.setPointerCapture(e.pointerId);
    } catch {}
    let angle = clampRatio(rimRatio(e, el)) * 360;
    let lastRaw = angle;
    deps.setPreviewTime(clampRatio(angle / 360) * deps.getDuration());
    const move = (ev: PointerEvent): void => {
      const raw = rimRatio(ev, el) * 360;
      let delta = raw - lastRaw;
      if (delta > 180) delta -= 360;
      if (delta < -180) delta += 360;
      lastRaw = raw;
      angle = Math.min(360, Math.max(0, angle + delta));
      deps.setPreviewTime(clampRatio(angle / 360) * deps.getDuration());
    };
    const cancelDrag = (): void => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", up);
      deps.setSeeking(false);
      seekEnd = null;
      deps.anchorSmooth(deps.getTime());
    };
    const up = (): void => {
      const value = deps.getPreviewTime();
      cancelDrag();
      commitSeek(value);
    };
    seekEnd = cancelDrag;
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", up);
  }

  function onRimDown(e: PointerEvent): void {
    beginSeek(e, e.currentTarget as SVGGraphicsElement);
  }

  function endSeekDrag(): void {
    if (!deps.getSeeking()) return;
    seekEnd?.();
  }

  return { stopRingAnim, startEndAnim, commitSeek, onSeekKeyDown, onRimDown, endSeekDrag };
}
