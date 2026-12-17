import { listen } from "@tauri-apps/api/event";
import { next, prev, pausePlayback, toggle, seekToTime, seekOffset } from "@lib/playback/playback.svelte";
import { setVolume, toggleMute, toggleShuffle, toggleLoop } from "@state/player.svelte";
import { getIsTrackPlaying, requestPlay } from "@state/now-playing.svelte";
import { getLibrary } from "@state/library.svelte";
import { vynl } from "@lib/api/vynl";

type ControlAction = {
  action: string;
  value?: number | null;
  query?: string | null;
};

function clamp01(n: number): number {
  return Math.max(0, Math.min(1, n));
}

function playQuery(query: string): void {
  const q = query.trim().toLowerCase();
  if (!q) return;
  const tracks = getLibrary();
  if (tracks.length === 0) return;
  const scored = tracks
    .map((t) => {
      const title = t.title.toLowerCase();
      const artist = t.artist.toLowerCase();
      const hay = `${title} ${artist}`.trim();
      let score = 0;
      if (title === q) score = 100;
      else if (hay === q) score = 95;
      else if (title.startsWith(q)) score = 80;
      else if (hay.startsWith(q)) score = 70;
      else if (title.includes(q)) score = 60;
      else if (hay.includes(q)) score = 50;
      else {
        const words = q.split(/\s+/).filter(Boolean);
        if (words.length > 0 && words.every((w) => hay.includes(w))) score = 40;
      }
      return { t, score };
    })
    .filter((x) => x.score > 0)
    .sort((a, b) => b.score - a.score || a.t.title.localeCompare(b.t.title));
  const best = scored[0]?.t;
  if (best) requestPlay(best.id, [best.path]);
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
