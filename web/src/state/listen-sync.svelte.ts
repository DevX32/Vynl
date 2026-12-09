import {
  getContextIndex,
  getContextQueuePaths,
  getContextQueueTracks,
  getCurrentId,
  getCurrentTime,
  getCurrentTrack,
  getIsTrackPlaying,
  getSeekVersion,
  getUserQueue,
  isSeekDragging,
  setContextQueue,
  clearUserQueue,
  addToQueue,
  addToQueueFront,
} from "@state/now-playing.svelte";
import { t } from "@lib/i18n";
import { getCatalogueTrack, registerCatalogueTracks } from "@state/catalogue.svelte";
import {
  getJamYou,
  isJamConnected,
  isJamGuestControl,
  isJamHost,
  isJamSocketOpen,
  jamNow,
  onJamEvent,
  sendJamNotice,
  sendJamRequest,
  sendJamState,
  sendJamTick,
  type JamQueueItem,
  type JamState,
  type JamTick,
} from "@state/listen-together.svelte";
import {
  next,
  pausePlayback,
  playTrack,
  prev,
  seekToTime,
  toggle,
} from "@lib/playback/playback.svelte";
import { catalogueIdFromPath, cataloguePath } from "@lib/api/catalogue";
import { extractVideoId, shareableCover } from "@lib/playback/playback-utils";

let started = false;
let offJam: (() => void) | null = null;
let tickTimer: number | null = null;
let lastMismatchVid = "";
let mismatchAttempts = 0;
let lastSyncAt = 0;

function trackVid(track: { path: string; sourceUrl?: string | null } | null | undefined): string {
  if (!track) return "";
  return catalogueIdFromPath(track.path) ?? extractVideoId(track.sourceUrl ?? "") ?? "";
}

function currentVid(): string {
  return trackVid(getCurrentTrack());
}

function jamCover(cover: string | null | undefined, vid: string): string {
  if (cover && /^https?:\/\//i.test(cover)) return cover;
  return getCatalogueTrack(vid)?.cover ?? shareableCover(vid, null);
}

function hostQueueItems(): JamQueueItem[] {
  const items: JamQueueItem[] = [];
  const seen = new Set<string>();
  for (const track of [...getUserQueue(), ...getContextQueueTracks()]) {
    const vid = trackVid(track);
    if (!vid || seen.has(vid)) continue;
    seen.add(vid);
    items.push({
      id: vid,
      title: track.title,
      artist: track.artist,
      duration: track.duration > 0 ? track.duration : null,
      cover: jamCover(track.cover, vid),
    });
  }
  return items;
}

let lastSentKey = "";
let lastSeekVersion = 0;

function sendState(force = false): void {
  if (!isJamConnected() || !isJamHost()) return;
  const vid = currentVid();
  if (!vid) return;
  const queue = hostQueueItems();
  if (!queue.some((i) => i.id === vid)) {
    const cur = getCurrentTrack();
    if (cur) {
      queue.unshift({
        id: vid,
        title: cur.title,
        artist: cur.artist,
        duration: cur.duration > 0 ? cur.duration : null,
        cover: jamCover(cur.cover, vid),
      });
    }
  }
  const at = queue.findIndex((i) => i.id === vid);
  const playing = getIsTrackPlaying();
  const key = `${vid}|${playing}|${at}|${queue
    .map((i) => `${i.id}:${i.title}:${i.artist}:${i.duration ?? ""}:${i.cover ?? ""}`)
    .join(",")}`;
  if (!force && key === lastSentKey) return;
  lastSentKey = key;
  lastSyncAt = Date.now();
  const pos = getCurrentTime();
  sendJamState({
    queue,
    index: at >= 0 ? at : getContextIndex(),
    id: vid,
    pos,
    playing,
  });
}

function sendTick(): void {
  if (!isJamConnected() || !isJamHost()) return;
  if (!getCurrentTrack()) return;
  lastSyncAt = Date.now();
  sendJamTick({
    id: currentVid(),
    pos: getCurrentTime(),
    playing: getIsTrackPlaying(),
  });
}

function alignPlaying(playing: boolean, vid: string): void {
  if (playing) {
    if (!getIsTrackPlaying()) toggle(true);
    return;
  }
  if (getIsTrackPlaying()) pausePlayback(true);
  window.setTimeout(() => {
    if (currentVid() === vid && getIsTrackPlaying()) pausePlayback(true);
  }, 800);
}

function targetPos(pos: number, playing: boolean, ts: number): number {
  if (!playing) return pos;
  return pos + Math.max(0, (jamNow() - ts) / 1000);
}

function applyState(state: JamState, ts: number): void {
  if (isJamHost() || !state.id) return;
  if (isJamGuestControl() && getUserQueue().length > 0) clearUserQueue();
  if (currentVid() === state.id) {
    lastMismatchVid = "";
    mismatchAttempts = 0;
  }
  const items = (state.queue ?? []).filter((i) => i && typeof i.id === "string" && i.id);
  if (items.length > 0) {
    registerCatalogueTracks(
      items.map((i) => ({
        id: i.id,
        title: i.title ?? "",
        artist: i.artist ?? "",
        artists: [{ name: i.artist ?? "", id: null }],
        album: null,
        duration: i.duration ?? null,
        cover: i.cover ?? null,
        explicit: false,
      })),
    );
  }
  const pos = targetPos(state.pos ?? 0, state.playing, ts);
  if (currentVid() !== state.id) {
    playTrack(
      state.id,
      items.map((i) => cataloguePath(i.id)),
      pos,
      true,
    );
  } else {
    const paths = items.map((i) => cataloguePath(i.id));
    if (paths.length > 0 && paths.join("\n") !== getContextQueuePaths().join("\n")) {
      setContextQueue(paths, Math.max(0, state.index ?? 0), cataloguePath(state.id), true);
    }
    if (!isSeekDragging() && Math.abs(getCurrentTime() - pos) > 1.5) {
      seekToTime(pos, true);
    }
  }
  alignPlaying(state.playing, state.id);
  if (currentVid() !== state.id) lastMismatchVid = state.id;
}

function applyTick(tick: JamTick, ts: number): void {
  if (isJamHost()) return;
  if (!tick.id) {
    if (tick.playing) alignPlaying(true, currentVid());
    return;
  }
  if (tick.id !== currentVid()) {
    if (lastMismatchVid !== tick.id) {
      lastMismatchVid = tick.id;
      mismatchAttempts = 0;
    }
    if (mismatchAttempts < 3 && isJamSocketOpen()) {
      mismatchAttempts++;
      sendJamRequest({ k: "sync" });
    }
    return;
  }
  lastMismatchVid = "";
  mismatchAttempts = 0;
  const pos = targetPos(tick.pos ?? 0, tick.playing, ts);
  if (!isSeekDragging() && Math.abs(getCurrentTime() - pos) > 1.5) {
    seekToTime(pos, true);
  }
  alignPlaying(tick.playing, tick.id);
}

function registerOne(raw: any): boolean {
  const id = typeof raw?.id === "string" ? raw.id : "";
  if (!id) return false;
  registerCatalogueTracks([
    {
      id,
      title: raw.title ?? "",
      artist: raw.artist ?? "",
      artists: [{ name: raw.artist ?? "", id: null }],
      album: null,
      duration: typeof raw.duration === "number" ? raw.duration : null,
      cover: typeof raw.cover === "string" ? raw.cover : null,
      explicit: false,
    },
  ]);
  return true;
}

function handleReq(cmd: any): void {
  if (!isJamHost()) return;
  switch (cmd?.k) {
    case "toggle":
      toggle();
      sendState(true);
      break;
    case "skip":
      next();
      sendState(true);
      break;
    case "prev":
      prev();
      sendState(true);
      break;
    case "seek":
      if (typeof cmd.pos === "number") {
        seekToTime(cmd.pos);
        sendState(true);
      }
      break;
    case "sync": {
      const now = Date.now();
      if (now - lastSyncAt >= 1000) {
        lastSyncAt = now;
        sendState(true);
      }
      break;
    }
    case "jump": {
      const items = hostQueueItems();
      const byVid = typeof cmd.vid === "string" ? items.find((i) => i.id === cmd.vid) : undefined;
      const item = byVid ?? items[typeof cmd.index === "number" ? cmd.index : -1];
      if (item) {
        playTrack(
          item.id,
          items.map((i) => cataloguePath(i.id)),
          0,
        );
        sendState(true);
      } else if (typeof cmd.vid === "string" && registerOne({ id: cmd.vid, ...cmd.track })) {
        playTrack(cmd.vid, [cataloguePath(cmd.vid)], 0);
        sendState(true);
      } else if (typeof cmd.vid === "string") {
        sendJamNotice(t("listenAlong.jumpMissed"));
      }
      break;
    }
    case "play": {
      if (!registerOne(cmd.track)) break;
      const vid = cmd.track.id as string;
      const items = hostQueueItems();
      const existing = items.find((i) => i.id === vid);
      if (existing) {
        playTrack(
          vid,
          items.map((i) => cataloguePath(i.id)),
          0,
        );
      } else {
        const queue = [
          ...items,
          {
            id: vid,
            title: cmd.track.title ?? "",
            artist: cmd.track.artist ?? "",
            duration: cmd.track.duration ?? null,
            cover: cmd.track.cover ?? null,
          },
        ];
        playTrack(
          vid,
          queue.map((i) => cataloguePath(i.id)),
          0,
        );
      }
      sendState(true);
      break;
    }
    case "add":
      if (registerOne(cmd.track)) addToQueue(cataloguePath(cmd.track.id));
      break;
    case "next":
      if (registerOne(cmd.track)) {
        addToQueueFront(cataloguePath(cmd.track.id));
        next();
        sendState(true);
      }
      break;
  }
}

export function initListenSync(): void {
  if (started) return;
  started = true;

  offJam = onJamEvent((e) => {
    switch (e.type) {
      case "welcome":
        if (isJamHost()) sendState(true);
        else if (e.state) applyState(e.state, e.state.ts ?? e.now);
        else if (e.tick) applyTick(e.tick, e.tick.ts ?? e.now);
        break;
      case "state":
        applyState(e.state, e.ts);
        break;
      case "tick":
        applyTick(e.tick, e.ts);
        break;
      case "req":
        handleReq(e.cmd);
        break;
      case "members":
        if (e.host && e.host === getJamYou() && isJamHost()) sendState(true);
        break;
      case "closed":
        lastSentKey = "";
        lastMismatchVid = "";
        mismatchAttempts = 0;
        break;
    }
  });

  $effect(() => {
    const id = getCurrentId();
    const playing = getIsTrackPlaying();
    const idx = getContextIndex();
    const queue = getContextQueueTracks();
    const seekVersion = getSeekVersion();
    void id;
    void playing;
    void idx;
    void queue;
    if (isSeekDragging()) return;
    const seeked = seekVersion !== lastSeekVersion;
    lastSeekVersion = seekVersion;
    sendState(seeked);
  });

  tickTimer = window.setInterval(sendTick, 2000);
}

export function disposeListenSync(): void {
  started = false;
  offJam?.();
  offJam = null;
  if (tickTimer !== null) {
    window.clearInterval(tickTimer);
    tickTimer = null;
  }
}
