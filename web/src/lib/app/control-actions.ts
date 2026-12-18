import { listen } from "@tauri-apps/api/event";
import { next, prev, pausePlayback, toggle, seekToTime, seekOffset } from "@lib/playback/playback.svelte";
import { setVolume, toggleMute, toggleShuffle, toggleLoop } from "@state/player.svelte";
import { getIsTrackPlaying, requestPlay } from "@state/now-playing.svelte";
import { getLibrary } from "@state/library.svelte";
import { vynl } from "@lib/api/vynl";
import { cataloguePath } from "@lib/api/catalogue";
import { getCurrentPlaylists, refreshPlaylistMeta, tracksOf } from "@state/playlists.svelte";

type ControlAction = {
  action: string;
  value?: number | null;
  query?: string | null;
};

function clamp01(n: number): number {
  return Math.max(0, Math.min(1, n));
}

async function playLocalPlaylistByName(name: string): Promise<boolean> {
  let metas = getCurrentPlaylists();
  if (metas.length === 0) {
    await refreshPlaylistMeta().catch(() => {});
    metas = getCurrentPlaylists();
  }
  const needle = name.toLowerCase();
  const local = metas.find((p) => p.name.toLowerCase() === needle)
    ?? metas.find((p) => p.name.toLowerCase().includes(needle));
  if (!local) return false;
  const pl = await vynl.getPlaylist(local.id);
  if (!pl) return false;
  const tracks = tracksOf(pl);
  if (tracks.length > 0) {
    requestPlay(tracks[0].id, tracks.map((t) => t.path));
    return true;
  }
  if (pl.streams.length > 0) {
    requestPlay(pl.streams[0].id, pl.streams.map((t) => cataloguePath(t.id)));
    return true;
  }
  return false;
}

async function playQuery(query: string): Promise<void> {
  const raw = query.trim().replace(/^(play|put on|listen to)\s+/i, "").trim();
  if (!raw) return;
  const lower = raw.toLowerCase();
  const kind = lower.startsWith("playlist ") ? "playlist"
    : lower.startsWith("album ") ? "album"
    : lower.startsWith("artist ") ? "artist"
    : "song";
  const q = (kind === "song" ? raw : raw.slice(kind.length).trim()).trim();
  if (!q) return;

  if (kind === "song") {
    const tracks = getLibrary();
    const needle = q.toLowerCase();
    const scored = tracks
      .map((t) => {
        const title = t.title.toLowerCase();
        const artist = t.artist.toLowerCase();
        const hay = `${title} ${artist}`.trim();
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
    const best = scored[0]?.t;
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
      requestPlay(detail.tracks[0].id, detail.tracks.map((t) => cataloguePath(t.id)));
      return;
    }

    const results = await vynl.catalogueSearch(q);
    if (kind === "album") {
      const al = results.albums[0];
      if (!al) return;
      const detail = await vynl.catalogueAlbum(al.id);
      if (detail.tracks.length === 0) return;
      requestPlay(detail.tracks[0].id, detail.tracks.map((t) => cataloguePath(t.id)));
      return;
    }
    if (kind === "artist") {
      const ar = results.songs.find((s) => s.artist.toLowerCase().includes(q.toLowerCase())) ?? results.songs[0];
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
    case "toggle-mute":
      toggleMute();
      break;
    case "shuffle":
    case "toggle-shuffle":
      toggleShuffle();
      break;
    case "loop":
    case "toggle-loop":
    case "repeat":
      toggleLoop();
      break;
    case "volume":
    case "set-volume":
    case "setvolume": {
      if (typeof a.value !== "number" || !Number.isFinite(a.value)) break;
      const v = a.value > 1 ? a.value / 100 : a.value;
      setVolume(clamp01(v));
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
