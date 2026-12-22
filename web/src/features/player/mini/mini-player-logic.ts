import type { LyricLine } from "@lib/lyrics/parse";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  currentMonitor,
  getCurrentWindow,
  PhysicalPosition,
  PhysicalSize,
} from "@tauri-apps/api/window";
import { getLibrary, refreshLibrary } from "@state/library.svelte";
import { vynl } from "@lib/api/vynl";
import { applyAccentColor } from "@lib/util/color";
import { applyTheme } from "@lib/app/theme";
import { MINI_STATE_EVENT, requestMiniState, sendMiniClosed } from "@lib/app/mini-sync";
import type { MiniSyncState } from "@lib/api/types";
import {
  RESYNC_SECS,
  WINDOW_SIZE,
  RIM_MID,
  RIM_R,
  RING_R,
  RING_STEP,
  VOLUME_KEY,
  MUTED_KEY,
  ACCENT_KEY,
  VOL_IDLE_MS,
} from "./mini-player-shared";
export {
  RESYNC_SECS,
  WINDOW_SIZE,
  RIM_MID,
  RIM_R,
  RING_R,
  RING_STEP,
  VOLUME_KEY,
  MUTED_KEY,
  ACCENT_KEY,
  VOL_IDLE_MS,
};

export type MiniPlayerCtx = {
  getTrack: () => MiniSyncState["track"];
  setTrack: (v: MiniSyncState["track"]) => void;
  getTime: () => number;
  setTime: (v: number) => void;
  getSmoothTime: () => number;
  setSmoothTime: (v: number) => void;
  getDuration: () => number;
  setDuration: (v: number) => void;
  setPlaying: (v: boolean) => void;
  setShuffle: (v: boolean) => void;
  setLoopMode: (v: "off" | "all" | "one") => void;
  setLyricsOpen: (v: boolean) => void;
  setVolume: (v: number) => void;
  setMuted: (v: boolean) => void;
  closeMenu: () => void;
  hideVolume: () => void;
  anchorSmooth: (value: number, now?: number) => void;
  stopRingAnim: () => void;
  startEndAnim: (from: number) => void;
  getSeekGuard: () => { target: number; until: number } | null;
  setSeekGuard: (v: { target: number; until: number } | null) => void;
  getRingAnim: () => number;
  getSmoothAnchor: () => number;
  getSmoothAt: () => number;
  getSmoothRate: () => number;
  setSmoothAnchor: (v: number) => void;
  setSmoothAt: (v: number) => void;
  setSmoothRate: (v: number) => void;
  syncVolumeFromStorage: () => void;
  syncAccentFromStorage: () => void;
  syncThemeFromStorage: () => void;
  onKey: (e: KeyboardEvent) => void;
  onSeekEnd: () => void;
  clearVolTimer: () => void;
};

export function loadVolume(): number {
  if (typeof localStorage === "undefined") return 0.3;
  const raw = Number(localStorage.getItem(VOLUME_KEY) ?? "0.3");
  return Number.isFinite(raw) ? Math.min(1, Math.max(0, raw)) : 0.3;
}

export function loadMuted(): boolean {
  if (typeof localStorage === "undefined") return false;
  return localStorage.getItem(MUTED_KEY) === "1";
}

export function clampRatio(ratio: number): number {
  return Math.min(1, Math.max(0, ratio));
}

export function activeLyricIndex(list: LyricLine[], t: number): number {
  let lo = 0;
  let hi = list.length - 1;
  let idx = -1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    const time = list[mid].time;
    if (time >= 0 && time <= t) {
      idx = mid;
      lo = mid + 1;
    } else if (time > t) hi = mid - 1;
    else lo = mid + 1;
  }
  if (idx >= 0 && idx === list.length - 1 && t - list[idx].time > 10) return -1;
  return idx;
}

export function rimRatio(e: PointerEvent, el: SVGGraphicsElement): number {
  const r = el.getBoundingClientRect();
  const dx = e.clientX - (r.left + r.width / 2);
  const dy = e.clientY - (r.top + r.height / 2);
  return (((Math.atan2(dy, dx) * 180) / Math.PI + 90 + 360) % 360) / 360;
}

export function arcPath(ratio: number): string {
  const sweep = Math.min(0.9999, Math.max(0, ratio)) * Math.PI * 2;
  const x = RIM_MID + RIM_R * Math.sin(sweep);
  const y = RIM_MID - RIM_R * Math.cos(sweep);
  const large = sweep > Math.PI ? 1 : 0;
  return `M ${RIM_MID} ${RIM_MID - RIM_R} A ${RIM_R} ${RIM_R} 0 ${large} 1 ${x} ${y}`;
}

export function slot(i: number): string {
  const rad = ((i * RING_STEP - 90) * Math.PI) / 180;
  const x = Math.round(Math.cos(rad) * RING_R);
  const y = Math.round(Math.sin(rad) * RING_R);
  return `--x:${x}px;--y:${y}px;--i:${i};`;
}

export function mountMiniPlayer(ctx: MiniPlayerCtx): () => void {
  const win = getCurrentWindow();

  async function anchorInitial(): Promise<void> {
    try {
      const scale = await win.scaleFactor();
      const mon = await currentMonitor();
      if (!mon) return;
      const size = Math.round(WINDOW_SIZE * scale);
      await win.setSize(new PhysicalSize(size, size));
      const wa = mon.workArea;
      await win.setPosition(
        new PhysicalPosition(
          wa.position.x + Math.round(16 * scale),
          wa.position.y + wa.size.height - size - Math.round(16 * scale),
        ),
      );
    } catch (e) {
      console.warn("mini dock anchor failed:", e);
    }
  }

  void (async () => {
    try {
      const settings = await vynl.getSettings();
      applyTheme(settings.theme, false);
      applyAccentColor(settings.accentColor, false);
      ctx.syncAccentFromStorage();
    } catch {}
  })();
  requestMiniState();
  void anchorInitial();

  const offTick = vynl.onPlaybackTick((tick) => {
    const now = performance.now();
    let position = tick.position;
    const seekGuard = ctx.getSeekGuard();
    if (seekGuard) {
      const stale =
        Math.abs(position - seekGuard.target) > 1.5 && performance.now() < seekGuard.until;
      if (stale) position = ctx.getTime();
      else ctx.setSeekGuard(null);
    }
    if (tick.duration && tick.duration > 0) ctx.setDuration(tick.duration);
    const duration = ctx.getDuration();
    const endedByReset =
      !tick.finished &&
      !tick.playing &&
      !ctx.getSeekGuard() &&
      duration > 0 &&
      ctx.getSmoothTime() > duration - 2 &&
      tick.position < 0.5;
    if (tick.finished || endedByReset) {
      ctx.setPlaying(false);
      ctx.setSmoothAt(0);
      ctx.setTime(duration);
      ctx.stopRingAnim();
      ctx.startEndAnim(ctx.getSmoothTime());
      return;
    }
    if (tick.playing) ctx.stopRingAnim();
    if (ctx.getRingAnim()) return;
    ctx.setTime(position);
    ctx.setPlaying(tick.playing && !tick.finished);
    if (!tick.playing || tick.finished) {
      ctx.anchorSmooth(position, now);
    } else if (!ctx.getSeekGuard()) {
      if (!ctx.getSmoothAt()) {
        ctx.anchorSmooth(position, now);
      } else {
        const elapsed = (now - ctx.getSmoothAt()) / 1000;
        const shown = ctx.getSmoothAnchor() + elapsed * ctx.getSmoothRate();
        const error = position - shown;
        if (Math.abs(error) > RESYNC_SECS) {
          ctx.anchorSmooth(position, now);
        } else {
          ctx.setSmoothAnchor(shown);
          ctx.setSmoothAt(now);
          ctx.setSmoothTime(shown);
          ctx.setSmoothRate(Math.min(1.06, Math.max(0.94, 1 + error / 4)));
        }
      }
    }
  });

  let disposed = false;
  let offSync: UnlistenFn | null = null;
  let offClose: UnlistenFn | null = null;
  void listen<MiniSyncState>(MINI_STATE_EVENT, (e) => {
    const nextState = e.payload;
    if (!nextState) return;
    const changed = nextState.track?.id !== ctx.getTrack()?.id;
    ctx.setTrack(nextState.track);
    ctx.setPlaying(nextState.playing);
    if (!nextState.playing) ctx.anchorSmooth(ctx.getTime());
    ctx.setShuffle(nextState.shuffle ?? false);
    ctx.setLoopMode(nextState.loop ?? "off");
    ctx.setLyricsOpen(nextState.lyricsOpen ?? false);
    if (typeof nextState.volume === "number")
      ctx.setVolume(Math.min(1, Math.max(0, nextState.volume)));
    if (typeof nextState.muted === "boolean") ctx.setMuted(nextState.muted);
    if (nextState.track) {
      ctx.setDuration(nextState.track.duration);
      if (changed) {
        ctx.stopRingAnim();
        ctx.setTime(0);
        ctx.anchorSmooth(0);
      }
    } else {
      ctx.stopRingAnim();
      ctx.setDuration(0);
      ctx.setTime(0);
      ctx.anchorSmooth(0);
    }
  }).then((fn) => {
    if (disposed) fn();
    else offSync = fn;
  });

  void win
    .onCloseRequested((event) => {
      event.preventDefault();
      ctx.closeMenu();
      sendMiniClosed();
      void win.hide();
    })
    .then((fn) => {
      if (disposed) fn();
      else offClose = fn;
    });

  const onStorage = (): void => {
    ctx.syncVolumeFromStorage();
    ctx.syncAccentFromStorage();
    ctx.syncThemeFromStorage();
  };
  window.addEventListener("storage", onStorage);
  const onBlur = (): void => {
    ctx.closeMenu();
    ctx.hideVolume();
  };
  window.addEventListener("blur", onBlur);
  window.addEventListener("keydown", ctx.onKey);

  void (async () => {
    try {
      await refreshLibrary();
      const saved = await vynl.loadNowPlaying();
      if (!saved) return;
      const tracks = getLibrary();
      const hit =
        tracks.find((item) => item.id === saved.id) ??
        tracks.find((item) => item.path === saved.path);
      if (hit) {
        ctx.setTrack({
          id: hit.id,
          path: hit.path,
          title: hit.title,
          artist: hit.artist,
          album: hit.album,
          cover: hit.cover,
          duration: hit.duration,
        });
        if (hit.duration > 0) ctx.setDuration(hit.duration);
      }
      const savedTime = saved.time ?? 0;
      ctx.setTime(savedTime);
      ctx.anchorSmooth(savedTime);
    } catch (e) {
      console.warn("mini restore failed:", e);
    }
  })();

  return () => {
    disposed = true;
    ctx.onSeekEnd();
    offTick();
    offSync?.();
    offClose?.();
    ctx.clearVolTimer();
    ctx.stopRingAnim();
    window.removeEventListener("storage", onStorage);
    window.removeEventListener("blur", onBlur);
    window.removeEventListener("keydown", ctx.onKey);
  };
}
