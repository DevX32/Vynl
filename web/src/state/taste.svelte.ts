import type { CatalogueTrack, LibraryTrack, TasteEntry } from "@lib/types";
import { cataloguePath } from "@lib/catalogue";
import { readStringSet } from "@lib/storage";
import { vynl } from "@lib/vynl";
import {
  getCatalogueTrack,
  enrichCatalogueTrack,
  removeFromCatalogueTaste,
} from "./catalogue.svelte";
import { scheduleCloudSyncPush } from "./sync.svelte";

const TASTE_KEY = "vynl.taste.v1";
const TASTE_SYNCED_KEY = "vynl.taste.synced";
const DISMISSED_KEY = "vynl.taste.dismissed.v1";
const MAX_ENTRIES = 160;
const MAX_DISMISSED = 500;

function isArtistRef(value: unknown): boolean {
  if (!value || typeof value !== "object") return false;
  const ref = value as Record<string, unknown>;
  return (
    typeof ref.name === "string" &&
    (ref.id === null || typeof ref.id === "string")
  );
}

function isTrack(value: unknown): value is CatalogueTrack {
  if (!value || typeof value !== "object") return false;
  const track = value as Record<string, unknown>;
  const album = track.album as Record<string, unknown> | null;
  return (
    typeof track.id === "string" &&
    track.id.length > 0 &&
    typeof track.title === "string" &&
    typeof track.artist === "string" &&
    Array.isArray(track.artists) &&
    track.artists.every(isArtistRef) &&
    (album === null ||
      (typeof album === "object" &&
        typeof album.name === "string" &&
        (album.id === null || typeof album.id === "string"))) &&
    (track.duration === null || typeof track.duration === "number") &&
    (track.cover === null || typeof track.cover === "string") &&
    typeof track.explicit === "boolean"
  );
}

function isEntry(value: unknown): value is TasteEntry {
  if (!value || typeof value !== "object") return false;
  const entry = value as Record<string, unknown>;
  return (
    isTrack(entry.track) &&
    typeof entry.plays === "number" &&
    Number.isFinite(entry.plays) &&
    entry.plays >= 0 &&
    typeof entry.lastPlayed === "number" &&
    Number.isFinite(entry.lastPlayed) &&
    typeof entry.liked === "boolean" &&
    (entry.likedAt === null || typeof entry.likedAt === "number")
  );
}

function loadTaste(): TasteEntry[] {
  if (typeof localStorage === "undefined") return [];
  try {
    const raw = localStorage.getItem(TASTE_KEY);
    if (!raw) return [];
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed.filter(isEntry);
  } catch (error) {
    console.warn("taste profile load failed:", error);
    return [];
  }
}

function loadDismissed(): Set<string> {
  return readStringSet(DISMISSED_KEY);
}

let _entries = $state<TasteEntry[]>(loadTaste());
let _dismissed = $state<Set<string>>(loadDismissed());

function persistLocal(): void {
  if (typeof localStorage === "undefined") return;
  try {
    localStorage.setItem(TASTE_KEY, JSON.stringify(_entries));
  } catch (error) {
    console.warn("taste profile save failed:", error);
  }
}

function markSynced(): void {
  if (typeof localStorage === "undefined") return;
  try {
    localStorage.setItem(TASTE_SYNCED_KEY, "1");
  } catch (error) {
    console.warn("taste synced flag save failed:", error);
  }
}

function persistDismissed(): void {
  if (typeof localStorage === "undefined") return;
  try {
    localStorage.setItem(DISMISSED_KEY, JSON.stringify([..._dismissed]));
  } catch (error) {
    console.warn("taste dismissed list save failed:", error);
  }
}

let saveChain: Promise<void> = Promise.resolve();

function queueTasteSave(entries: TasteEntry[]): Promise<void> {
  saveChain = saveChain
    .catch(() => {})
    .then(async () => {
      await vynl.tasteSave(entries);
      markSynced();
    })
    .catch((error) => {
      console.warn("taste profile sync failed:", error);
    });
  return saveChain;
}

function persist(): void {
  persistLocal();
  void queueTasteSave(_entries.map((entry) => ({ ...entry })));
}

function commit(next: TasteEntry[]): void {
  _entries = next;
  persist();
  scheduleCloudSyncPush(4000, { taste: true });
}

function mergeTaste(local: TasteEntry[], stored: TasteEntry[]): TasteEntry[] {
  const byId = new Map<string, TasteEntry>();
  for (const entry of stored) byId.set(entry.track.id, entry);
  for (const entry of local) {
    const remote = byId.get(entry.track.id);
    if (!remote) {
      byId.set(entry.track.id, entry);
      continue;
    }
    const touched = (e: TasteEntry): number =>
      Math.max(e.lastPlayed, e.likedAt ?? 0);
    const winner = touched(entry) >= touched(remote) ? entry : remote;
    byId.set(entry.track.id, {
      ...winner,
      plays: Math.max(entry.plays, remote.plays),
    });
  }
  return trim([...byId.values()]);
}

let hydrationInFlight: Promise<void> | null = null;

export function hydrateTaste(): Promise<void> {
  if (hydrationInFlight) return hydrationInFlight;
  const task = hydrateTasteInner().finally(() => {
    if (hydrationInFlight === task) hydrationInFlight = null;
  });
  hydrationInFlight = task;
  return task;
}

async function hydrateTasteInner(): Promise<void> {
  try {
    const stored = await vynl.tasteLoad();
    if (stored.length > 0) {
      _entries = mergeTaste(_entries, stored);
      persistLocal();
      void queueTasteSave(_entries.map((entry) => ({ ...entry })));
      return;
    }
    if (_entries.length > 0) await queueTasteSave(_entries);
  } catch (error) {
    console.warn("taste profile hydrate failed:", error);
  }
}

function mergeTrack(
  current: CatalogueTrack,
  patch: CatalogueTrack,
): CatalogueTrack {
  const artists =
    patch.artists.length > 0
      ? patch.artists.map((artist) => {
          if (artist.id) return artist;
          const match = current.artists.find(
            (known) => known.name === artist.name && known.id,
          );
          return match ?? artist;
        })
      : current.artists;
  const album = patch.album
    ? {
        name: patch.album.name || current.album?.name || "",
        id: patch.album.id ?? current.album?.id ?? null,
      }
    : current.album;
  return {
    ...current,
    ...patch,
    artists,
    album,
    duration:
      Number.isFinite(patch.duration) && (patch.duration ?? 0) > 0
        ? (patch.duration as number)
        : current.duration,
    cover: patch.cover ?? current.cover,
  };
}

function trim(entries: TasteEntry[]): TasteEntry[] {
  if (entries.length <= MAX_ENTRIES) return entries;
  const now = Date.now();
  return entries
    .slice()
    .sort((a, b) => {
      if (a.liked !== b.liked) return a.liked ? -1 : 1;
      const diff = effectiveScore(b, now) - effectiveScore(a, now);
      if (diff !== 0) return diff;
      return b.lastPlayed - a.lastPlayed;
    })
    .slice(0, MAX_ENTRIES);
}

function undismiss(id: string): void {
  if (!id || !_dismissed.has(id)) return;
  const next = new Set(_dismissed);
  next.delete(id);
  _dismissed = next;
  persistDismissed();
}

export function recordTastePlay(track: CatalogueTrack): void {
  track = enrichCatalogueTrack(track);
  if (!track.id) return;
  undismiss(track.id);
  const now = Date.now();
  const existing = _entries.find((entry) => entry.track.id === track.id);
  if (existing) {
    commit(
      _entries.map((entry) =>
        entry.track.id === track.id
          ? {
              ...entry,
              track: mergeTrack(entry.track, track),
              plays: entry.plays + 1,
              lastPlayed: now,
            }
          : entry,
      ),
    );
    return;
  }

  commit(
    trim([
      ..._entries,
      {
        track,
        plays: 1,
        lastPlayed: now,
        liked: false,
        likedAt: null,
      },
    ]),
  );
}

export function getTasteLikedIds(): ReadonlySet<string> {
  return new Set(
    _entries.filter((entry) => entry.liked).map((entry) => entry.track.id),
  );
}

export function toggleTasteLike(track: CatalogueTrack): boolean {
  track = enrichCatalogueTrack(track);
  const now = Date.now();
  const existing = _entries.find((entry) => entry.track.id === track.id);
  if (!existing) {
    undismiss(track.id);
    commit(
      trim([
        ..._entries,
        {
          track,
          plays: 0,
          lastPlayed: 0,
          liked: true,
          likedAt: now,
        },
      ]),
    );
    return true;
  }

  const liked = !existing.liked;
  if (liked) undismiss(track.id);
  commit(
    _entries
      .map((entry) =>
        entry.track.id === track.id
          ? {
              ...entry,
              track: mergeTrack(entry.track, track),
              liked,
              likedAt: liked ? now : null,
            }
          : entry,
      )
      .filter((entry) => entry.liked || entry.plays > 0),
  );
  return liked;
}

export function getLikedTracks(): CatalogueTrack[] {
  return _entries
    .filter((entry) => entry.liked)
    .sort((a, b) => (b.likedAt ?? 0) - (a.likedAt ?? 0))
    .map((entry) => enrichCatalogueTrack(entry.track));
}

export function getLikedStreamTracks(): LibraryTrack[] {
  return _entries
    .filter((entry) => entry.liked)
    .sort((a, b) => (b.likedAt ?? 0) - (a.likedAt ?? 0))
    .map((entry) => {
      const track = enrichCatalogueTrack(entry.track);
      const known = getCatalogueTrack(track.id);
      const duration =
        Number.isFinite(track.duration) && (track.duration ?? 0) > 0
          ? (track.duration as number)
          : known && known.duration > 0
            ? known.duration
            : Number.isFinite(track.duration)
              ? (track.duration ?? 0)
              : 0;
      return {
        id: track.id,
        path: cataloguePath(track.id),
        title: track.title,
        artist: track.artist,
        album: track.album?.name ?? "",
        year: null,
        duration,
        cover: track.cover ?? known?.cover ?? null,
        trackNumber: null,
        lyrics: null,
        ext: "webm",
        mtime: null,
        addedAt: entry.likedAt,
      };
    });
}

function effectiveScore(entry: TasteEntry, now: number): number {
  const daysSincePlay = entry.lastPlayed ? (now - entry.lastPlayed) / 86_400_000 : 365;
  const recency = Math.max(0, 14 - daysSincePlay) / 7;
  const likedRecency = entry.likedAt ? Math.max(0, 30 - (now - entry.likedAt) / 86_400_000) / 30 : 0;
  const decay = Math.max(0.25, 1 - daysSincePlay / 180);
  return (entry.liked ? 6 : 0) + Math.min(entry.plays, 12) * 0.6 * decay + recency + likedRecency;
}

export function getTasteSeeds(limit = 6): string[] {
  const now = Date.now();
  const ranked = _entries
    .filter((entry) => (entry.liked || entry.plays > 0) && !_dismissed.has(entry.track.id))
    .map((entry) => {
      const artist = (entry.track.artist || "").trim().toLowerCase();
      return { id: entry.track.id, score: effectiveScore(entry, now), lastPlayed: entry.lastPlayed, artist };
    })
    .sort((a, b) => b.score - a.score || b.lastPlayed - a.lastPlayed);

  const picked: string[] = [];
  const artistCounts = new Map<string, number>();
  for (const entry of ranked) {
    const count = artistCounts.get(entry.artist) ?? 0;
    if (entry.artist && count >= 2) continue;
    picked.push(entry.id);
    if (entry.artist) artistCounts.set(entry.artist, count + 1);
    if (picked.length >= limit) return picked;
  }
  for (const entry of ranked) {
    if (picked.includes(entry.id)) continue;
    picked.push(entry.id);
    if (picked.length >= limit) break;
  }
  return picked;
}

export function getTasteProfileKey(): string {
  const now = Date.now();
  const liked = _entries
    .filter((entry) => entry.liked && !_dismissed.has(entry.track.id))
    .map((entry) => entry.track.id)
    .sort();
  const topPlayed = _entries
    .filter((entry) => entry.plays > 0 && !_dismissed.has(entry.track.id))
    .slice()
    .sort((a, b) => effectiveScore(b, now) - effectiveScore(a, now) || b.lastPlayed - a.lastPlayed)
    .slice(0, 5)
    .map((entry) => entry.track.id);
  return `${liked.join(",")}|${topPlayed.join(",")}`;
}

export function getTasteSummary(): {
  liked: number;
  played: number;
  entries: number;
  dismissed: number;
} {
  return {
    liked: _entries.filter((entry) => entry.liked).length,
    played: _entries.filter((entry) => entry.plays > 0).length,
    entries: _entries.length,
    dismissed: _dismissed.size,
  };
}

export function dismissTasteTrack(id: string): void {
  if (!id || _dismissed.has(id)) return;
  const next = new Set(_dismissed);
  next.add(id);
  if (next.size > MAX_DISMISSED) {
    const arr = [...next];
    _dismissed = new Set(arr.slice(arr.length - MAX_DISMISSED));
  } else {
    _dismissed = next;
  }
  persistDismissed();
  removeFromCatalogueTaste(id);
}

export function resetTaste(): void {
  _dismissed = new Set();
  persistDismissed();
  commit([]);
}
