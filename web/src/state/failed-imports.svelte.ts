export interface FailedTrack {
  title: string;
  artist: string;
}

const KEY = "vynl.failedImports";

function load(): Record<string, FailedTrack[]> {
  if (typeof localStorage === "undefined") return {};
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return {};
    const parsed = JSON.parse(raw) as Record<string, FailedTrack[]>;
    return parsed && typeof parsed === "object" ? parsed : {};
  } catch {
    return {};
  }
}

let byPlaylist = $state<Record<string, FailedTrack[]>>(load());

export function getFailedTracks(playlistId: string): FailedTrack[] {
  return byPlaylist[playlistId] ?? [];
}

export function setFailedTracks(playlistId: string, tracks: FailedTrack[]): void {
  const next = { ...byPlaylist };
  if (tracks.length === 0) {
    delete next[playlistId];
  } else {
    next[playlistId] = tracks.map((t) => ({ title: t.title, artist: t.artist }));
  }
  byPlaylist = next;
  try {
    localStorage.setItem(KEY, JSON.stringify(next));
  } catch {}
}
