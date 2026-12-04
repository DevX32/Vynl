import { vynl } from "@lib/vynl";
import { listen } from "@tauri-apps/api/event";
import { getCurrentTrack, getCurrentTime, getIsTrackPlaying, requestPlay } from "@state/now-playing.svelte";
import { seekTo } from "@state/now-playing.svelte";
import { pausePlayback, toggle } from "@lib/playback-transport";
import { cataloguePath } from "@state/catalogue.svelte";

type Mode = "off" | "host" | "guest";

let _mode = $state<Mode>("off");
let _code = $state("");
let _error = $state<string | null>(null);
let _busy = $state(false);
let _lastTrackKey = "";
let timer: ReturnType<typeof setInterval> | null = null;
let unlisten: (() => void) | null = null;

export function getListenAlongMode() { return _mode; }
export function getListenAlongCode() { return _code; }
export function getListenAlongError() { return _error; }
export function getListenAlongBusy() { return _busy; }

function trackKey(t: { id: string; path: string } | null): string {
  if (!t) return "";
  if (t.id.startsWith("ytm:")) return t.id.slice(4);
  if (t.path.startsWith("ytm:")) return t.path.slice(4);
  return "";
}

function payload() {
  const t = getCurrentTrack();
  const vid = trackKey(t);
  return {
    track_id: vid,
    track_path: t?.path ?? "",
    title: t?.title ?? "",
    artist: t?.artist ?? "",
    cover: t?.cover ?? null,
    position: getCurrentTime(),
    playing: getIsTrackPlaying(),
  };
}

export async function startHosting(): Promise<void> {
  if (_busy) return;
  _busy = true; _error = null;
  try {
    _code = await vynl.listenAlongStart(payload());
    _mode = "host";
    startTimer(hostTick, 3000);
  } catch (e) {
    _error = String(e);
  } finally { _busy = false; }
}

async function hostTick(): Promise<void> {
  if (_mode !== "host" || !_code) return;
  try { await vynl.listenAlongUpdate(_code, payload()); } catch (e) { console.warn("listen along update failed", e); }
}

export async function stopHosting(): Promise<void> {
  if (_busy) return;
  _busy = true; _error = null;
  const code = _code;
  stopTimer();
  _mode = "off"; _code = ""; _lastTrackKey = "";
  try { if (code) await vynl.listenAlongStop(code); } catch (e) { console.warn("listen along stop failed", e); }
  finally { _busy = false; }
}

export async function joinListenAlong(code: string): Promise<void> {
  const c = code.trim().toUpperCase();
  if (!c || _busy) return;
  _busy = true; _error = null;
  try {
    const s = await vynl.listenAlongGet(c);
    if (!s) throw new Error("Session not found");
    _code = c; _mode = "guest"; _lastTrackKey = "";
    await applySession(s);
    startTimer(guestTick, 2500);
  } catch (e) {
    _error = String(e);
    _mode = "off"; _code = "";
  } finally { _busy = false; }
}

export async function leaveListenAlong(): Promise<void> {
  stopTimer();
  _mode = "off"; _code = ""; _error = null; _lastTrackKey = "";
}

async function guestTick(): Promise<void> {
  if (_mode !== "guest" || !_code) return;
  try {
    const s = await vynl.listenAlongGet(_code);
    if (!s) { _error = "Session ended"; await leaveListenAlong(); return; }
    await applySession(s);
  } catch (e) { console.warn("listen along poll failed", e); }
}

async function applySession(s: Record<string, unknown>): Promise<void> {
  const vid = String(s.track_id ?? "").trim();
  const playing = !!s.playing;
  const pos = Number(s.position ?? 0);
  if (!vid) return;
  if (vid !== _lastTrackKey) {
    _lastTrackKey = vid;
    requestPlay(cataloguePath(vid), [cataloguePath(vid)]);
    setTimeout(() => { if (Number.isFinite(pos) && pos > 0) seekTo(pos); }, 1200);
    return;
  }
  const cur = getCurrentTime();
  if (Number.isFinite(pos) && Math.abs(cur - pos) > 2.5) seekTo(pos);
  const isPlaying = getIsTrackPlaying();
  if (playing && !isPlaying) toggle();
  if (!playing && isPlaying) pausePlayback();
}

async function listenRealtime(fn: () => Promise<void>): Promise<void> {
  if (unlisten) { unlisten(); unlisten = null; }
  try {
    unlisten = await listen("listen-along:changed", () => { void fn(); });
  } catch (e) { console.warn("listen-along realtime unavailable", e); }
}

function startTimer(fn: () => Promise<void>, ms: number): void {
  stopTimer();
  timer = setInterval(() => { void fn(); }, ms);
  void fn();
  void listenRealtime(fn);
}
function stopTimer(): void {
  if (timer) { clearInterval(timer); timer = null; }
  if (unlisten) { unlisten(); unlisten = null; }
}
