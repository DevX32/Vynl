import { listen } from "@tauri-apps/api/event";
import {
  next,
  prev,
  pausePlayback,
  toggle,
  seekToTime,
  seekOffset,
  setVolumeAt,
} from "@lib/playback/playback.svelte";
import { toggleMiniWindow } from "@lib/app/mini-window.svelte";
import {
  toggleMute,
  toggleShuffle,
  toggleLoop,
  setMuted,
  setShuffle,
  setLoop,
  toggleLyrics,
  type LoopMode,
} from "@state/player.svelte";
import { getIsTrackPlaying, requestPlay, addToQueue } from "@state/now-playing.svelte";
import { getLibrary } from "@state/library.svelte";
import { vynl } from "@lib/api/vynl";
import { cataloguePath } from "@lib/api/catalogue";
import { getCurrentPlaylists, refreshPlaylistMeta, tracksOf } from "@state/playlists.svelte";
import { cancelSleepTimer, sleepAtEndOfTrack, startSleepTimer } from "@state/sleep-timer.svelte";

type ControlAction = {
  action: string;
  value?: number | null;
  query?: string | null;
};

function parseBool(v: unknown): boolean | null {
  if (typeof v === "boolean") return v;
  if (typeof v === "number") return v !== 0;
  if (typeof v !== "string") return null;
  const s = v.trim().toLowerCase();
  if (["1", "true", "on", "yes"].includes(s)) return true;
  if (["0", "false", "off", "no"].includes(s)) return false;
  return null;
}

function looksLikeLocalPath(s: string): boolean {
  return /^[a-zA-Z]:[\\/]/.test(s) || s.startsWith("\\\\") || s.startsWith("/");
}

function bestLocalTrack(query: string) {
  const needle = query.trim().toLowerCase();
  if (!needle) return null;
  const scored = getLibrary()
    .map((t) => {
      const title = t.title.toLowerCase();
      const hay = `${title} ${t.artist.toLowerCase()}`.trim();
      let score = 0;
      if (title === needle) score = 100;
      else if (hay === needle) score = 95;
      else if (title.startsWith(needle)) score = 80;
      else if (hay.startsWith(needle)) score = 70;
      else if (title.includes(needle)) score = 60;
      else if (hay.includes(needle)) score = 50;
      else {
        const words = needle.split(/\s+/).filter(Boolean);
        if (words.length > 0 && words.every((w) => hay.includes(w))) score = 40;
      }
      return { t, score };
    })
    .filter((x) => x.score > 0)
    .sort((a, b) => b.score - a.score || a.t.title.localeCompare(b.t.title));
  return scored[0]?.t ?? null;
}

function parseLoop(v: unknown): LoopMode | null {
  if (typeof v !== "string") return null;
  const s = v.trim().toLowerCase();
  if (s === "off" || s === "all" || s === "one") return s;
  return null;
}

function actionText(a: ControlAction): string {
  return typeof a.query === "string" && a.query.trim() ? a.query.trim() : "";
}

async function playById(raw: string): Promise<void> {
  const id = raw.trim();
  if (!id) return;
  const local = getLibrary().find((t) => t.id === id || t.path === id);
  if (local) {
    requestPlay(local.id, [local.path]);
    return;
  }
  if (looksLikeLocalPath(id)) {
    requestPlay(id, [id]);
    return;
  }
  const vid = id.startsWith("vynl:catalogue:") ? id.slice("vynl:catalogue:".length) : id;
  requestPlay(vid, [cataloguePath(vid)]);
}

async function queueSongByQuery(query: string): Promise<void> {
  const q = query.trim();
  if (!q) return;
  const local = bestLocalTrack(q);
  if (local) {
    addToQueue(local.path);
    return;
  }
  try {
    const results = await vynl.catalogueSearch(q);
    const top = results.songs[0];
    if (top) addToQueue(cataloguePath(top.id));
  } catch (e) {
    console.warn("control action queue failed:", e);
  }
}

async function queueById(raw: string): Promise<void> {
  const id = raw.trim();
  if (!id) return;
  const local = getLibrary().find((t) => t.id === id || t.path === id);
  if (local) {
    addToQueue(local.path);
    return;
  }
  if (looksLikeLocalPath(id)) {
    addToQueue(id);
    return;
  }
  const vid = id.startsWith("vynl:catalogue:") ? id.slice("vynl:catalogue:".length) : id;
  addToQueue(cataloguePath(vid));
}

async function playLocalPlaylistByName(name: string): Promise<boolean> {
  let metas = getCurrentPlaylists();
  if (metas.length === 0) {
    await refreshPlaylistMeta().catch(() => {});
    metas = getCurrentPlaylists();
  }
  const needle = name.toLowerCase();
  const local =
    metas.find((p) => p.name.toLowerCase() === needle) ??
    metas.find((p) => p.name.toLowerCase().includes(needle));
  if (!local) return false;
  const pl = await vynl.getPlaylist(local.id);
  if (!pl) return false;
  const tracks = tracksOf(pl);
  if (tracks.length > 0) {
    requestPlay(
      tracks[0].id,
      tracks.map((t) => t.path),
    );
    return true;
  }
  if (pl.streams.length > 0) {
    requestPlay(
      pl.streams[0].id,
      pl.streams.map((t) => cataloguePath(t.id)),
    );
    return true;
  }
  return false;
}

async function playQuery(query: string): Promise<void> {
  const raw = query
    .trim()
    .replace(/^(play|put on|listen to)\s+/i, "")
    .trim();
  if (!raw) return;
  const lower = raw.toLowerCase();
  const kind = lower.startsWith("playlist ")
    ? "playlist"
    : lower.startsWith("album ")
      ? "album"
      : lower.startsWith("artist ")
        ? "artist"
        : "song";
  const q = (kind === "song" ? raw : raw.slice(kind.length).trim()).trim();
  if (!q) return;

  if (kind === "song") {
    const best = bestLocalTrack(q);
    if (best) {
      requestPlay(best.id, [best.path]);
      return;
    }
    if (await playLocalPlaylistByName(q)) return;
  }

  try {
    if (kind === "playlist") {
      if (await playLocalPlaylistByName(q)) return;
      const results = await vynl.catalogueSearch(q);
      const pl = results.playlists[0];
      if (!pl) return;
      const detail = await vynl.cataloguePlaylist(pl.id);
      if (detail.tracks.length === 0) return;
      requestPlay(
        detail.tracks[0].id,
        detail.tracks.map((t) => cataloguePath(t.id)),
      );
      return;
    }

    const results = await vynl.catalogueSearch(q);
    if (kind === "album") {
      const al = results.albums[0];
      if (!al) return;
      const detail = await vynl.catalogueAlbum(al.id);
      if (detail.tracks.length === 0) return;
      requestPlay(
        detail.tracks[0].id,
        detail.tracks.map((t) => cataloguePath(t.id)),
      );
      return;
    }
    if (kind === "artist") {
      const ar =
        results.songs.find((s) => s.artist.toLowerCase().includes(q.toLowerCase())) ??
        results.songs[0];
      if (ar) requestPlay(ar.id, [cataloguePath(ar.id)]);
      return;
    }

    const top = results.songs[0];
    if (top) requestPlay(top.id, [cataloguePath(top.id)]);
  } catch (e) {
    console.warn("control action catalogue play failed:", e);
  }
}

function handleControl(a: ControlAction): void {
  const action = (a.action || "").toLowerCase();
  switch (action) {
    case "toggle":
    case "playpause":
    case "play-pause":
      toggle(true);
      break;
    case "play":
    case "resume":
      if (typeof a.query === "string" && a.query.trim()) {
        playQuery(a.query);
        break;
      }
      if (!getIsTrackPlaying()) toggle(true);
      break;
    case "pause":
    case "stop":
      pausePlayback(true);
      break;
    case "next":
    case "skip":
      next();
      break;
    case "prev":
    case "previous":
    case "back":
      prev();
      break;
    case "mute":
    case "toggle-mute": {
      const v = parseBool(actionText(a)) ?? (typeof a.value === "number" ? a.value !== 0 : null);
      if (v === null) toggleMute();
      else setMuted(v);
      break;
    }
    case "shuffle":
    case "toggle-shuffle": {
      const v = parseBool(actionText(a)) ?? (typeof a.value === "number" ? a.value !== 0 : null);
      if (v === null) toggleShuffle();
      else setShuffle(v);
      break;
    }
    case "loop":
    case "toggle-loop":
    case "repeat": {
      const mode = parseLoop(actionText(a));
      if (mode) setLoop(mode);
      else toggleLoop();
      break;
    }
    case "lyrics":
    case "toggle-lyrics":
      toggleLyrics();
      break;
    case "fullscreen":
    case "toggle-fullscreen":
      document.dispatchEvent(new CustomEvent("vynl:toggle-fullscreen"));
      break;
    case "mini":
    case "toggle-mini":
      void toggleMiniWindow().catch((e) => console.warn("mini toggle failed:", e));
      break;
    case "volume":
    case "set-volume":
    case "setvolume": {
      if (typeof a.value !== "number" || !Number.isFinite(a.value)) break;
      const v = a.value > 1 ? a.value / 100 : a.value;
      setVolumeAt(v);
      break;
    }
    case "seek":
    case "seek-to":
    case "seekto": {
      if (typeof a.value !== "number" || !Number.isFinite(a.value)) break;
      seekToTime(Math.max(0, a.value), true);
      break;
    }
    case "seek-by":
    case "seekby": {
      if (typeof a.value !== "number" || !Number.isFinite(a.value)) break;
      seekOffset(a.value);
      break;
    }
    case "play-query":
    case "playquery":
    case "search":
    case "play-song":
    case "playsong": {
      if (typeof a.query === "string" && a.query.trim()) playQuery(a.query);
      break;
    }
    case "play-id":
    case "playid":
    case "play-track":
    case "playtrack": {
      const id = actionText(a) || (typeof a.value === "number" ? String(a.value) : "");
      if (id) void playById(id);
      break;
    }
    case "queue":
    case "enqueue":
    case "add-to-queue": {
      const idOrQuery = actionText(a);
      if (!idOrQuery) break;
      const local = getLibrary().find((t) => t.id === idOrQuery || t.path === idOrQuery);
      if (
        local ||
        idOrQuery.startsWith("vynl:catalogue:") ||
        /^[A-Za-z0-9_-]{11}$/.test(idOrQuery)
      ) {
        void queueById(idOrQuery);
      } else {
        void queueSongByQuery(idOrQuery);
      }
      break;
    }
    case "queue-id":
    case "queueid": {
      const id = actionText(a) || (typeof a.value === "number" ? String(a.value) : "");
      if (id) void queueById(id);
      break;
    }
    case "sleep":
    case "sleep-timer": {
      const mode = actionText(a).toLowerCase();
      if (mode === "off" || mode === "cancel" || mode === "none") {
        cancelSleepTimer();
        break;
      }
      if (mode === "end" || mode === "end-of-track" || a.value === -1) {
        sleepAtEndOfTrack();
        break;
      }
      if (typeof a.value === "number" && Number.isFinite(a.value) && a.value > 0) {
        startSleepTimer(a.value);
      }
      break;
    }
    default:
      break;
  }
}

export async function initControlActions(): Promise<() => void> {
  try {
    const pending = await vynl.takePendingControlAction().catch(() => null);
    if (pending) {
      try {
        handleControl(pending);
      } catch (e) {
        console.warn("control action failed:", e);
      }
    }
    return await listen<ControlAction>("vynl-control", (event) => {
      try {
        handleControl(event.payload);
      } catch (e) {
        console.warn("control action failed:", e);
      }
    });
  } catch (e) {
    console.warn("control action listener failed:", e);
    return () => {};
  }
}
