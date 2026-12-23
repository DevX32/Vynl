import type { CatalogueTrack, LibraryTrack, TasteEntry } from "@lib/api/types";
import { cataloguePath } from "@lib/api/catalogue";
import { readStringSet } from "@lib/util/storage";
import { vynl } from "@lib/api/vynl";
import { getCatalogueTrack, enrichCatalogueTrack } from "./catalogue.svelte";
import { removeFromCatalogueTaste } from "./taste-mix.svelte";

const TASTE_KEY = "vynl.taste.v1";
const DISMISSED_KEY = "vynl.taste.dismissed.v1";
const MAX_ENTRIES = 160;
const MAX_DISMISSED = 500;

function isArtistRef(value: unknown): boolean {
  if (!value || typeof value !== "object") return false;
  const ref = value as Record<string, unknown>;
  return typeof ref.name === "string" && (ref.id === null || typeof ref.id === "string");
}

function isTrack(value: unknown): value is CatalogueTrack {
  if (!value || typeof value !== "object") return false;
  const t = value as Record<string, unknown>;
  const album = t.album as Record<string, unknown> | null;
  return (
    typeof t.id === "string" &&
    t.id.length > 0 &&
    typeof t.title === "string" &&
    typeof t.artist === "string" &&
    Array.isArray(t.artists) &&
    t.artists.every(isArtistRef) &&
    (album === null ||
      (typeof album === "object" &&
        typeof album.name === "string" &&
        (album.id === null || typeof album.id === "string"))) &&
    (t.duration === null || typeof t.duration === "number") &&
    (t.cover === null || typeof t.cover === "string") &&
    typeof t.explicit === "boolean"
  );
}

function isEntry(value: unknown): value is TasteEntry {
  if (!value || typeof value !== "object") return false;
  const e = value as Record<string, unknown>;
  return (
    isTrack(e.track) &&
    typeof e.plays === "number" &&
    Number.isFinite(e.plays) &&
    e.plays >= 0 &&
    typeof e.lastPlayed === "number" &&
    Number.isFinite(e.lastPlayed) &&
    typeof e.liked === "boolean" &&
    (e.likedAt === null || typeof e.likedAt === "number")
  );
}

function loadTaste(): TasteEntry[] {
  if (typeof localStorage === "undefined") return [];
  try {
    const raw = localStorage.getItem(TASTE_KEY);
    if (!raw) return [];
    const parsed: unknown = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed.filter(isEntry) : [];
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
let saveChain: Promise<void> = Promise.resolve();
let hydrationInFlight: Promise<void> | null = null;

let tasteSaveTimer: ReturnType<typeof setTimeout> | null = null;

function persistLocalNow(): void {
  if (typeof localStorage === "undefined") return;
  try {
    localStorage.setItem(TASTE_KEY, JSON.stringify(_entries));
  } catch (error) {
    console.warn("taste profile save failed:", error);
  }
}

function persistLocal(): void {
  if (typeof localStorage === "undefined") return;
  if (tasteSaveTimer) clearTimeout(tasteSaveTimer);
  tasteSaveTimer = setTimeout(() => {
    tasteSaveTimer = null;
    persistLocalNow();
  }, 1500);
}

if (typeof window !== "undefined") {
  const flush = () => {
    if (!tasteSaveTimer) return;
    clearTimeout(tasteSaveTimer);
    tasteSaveTimer = null;
    persistLocalNow();
  };
  window.addEventListener("pagehide", flush);
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "hidden") flush();
  });
}

function persistDismissed(): void {
  if (typeof localStorage === "undefined") return;
  try {
    localStorage.setItem(DISMISSED_KEY, JSON.stringify([..._dismissed]));
  } catch (error) {
    console.warn("taste dismissed list save failed:", error);
  }
}

function queueTasteSave(entries: TasteEntry[]): Promise<void> {
  saveChain = saveChain
    .catch(() => {})
    .then(() => vynl.tasteSave(entries))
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
}

function effectiveScore(entry: TasteEntry, now: number): number {
  const daysSincePlay = entry.lastPlayed ? (now - entry.lastPlayed) / 86_400_000 : 365;
  const recency = Math.max(0, 14 - daysSincePlay) / 7;
  const likedRecency = entry.likedAt
    ? Math.max(0, 30 - (now - entry.likedAt) / 86_400_000) / 30
    : 0;
  const decay = Math.max(0.25, 1 - daysSincePlay / 180);
  return (entry.liked ? 6 : 0) + Math.min(entry.plays, 12) * 0.6 * decay + recency + likedRecency;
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

function mergeTrack(current: CatalogueTrack, patch: CatalogueTrack): CatalogueTrack {
  const artists =
    patch.artists.length > 0
      ? patch.artists.map((artist) => {
          if (artist.id) return artist;
          return (
            current.artists.find((known) => known.name === artist.name && !!known.id) ?? artist
          );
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

function mergeTaste(local: TasteEntry[], stored: TasteEntry[]): TasteEntry[] {
  const byId = new Map<string, TasteEntry>();
  for (const entry of stored) byId.set(entry.track.id, entry);
  for (const entry of local) {
    const remote = byId.get(entry.track.id);
    if (!remote) {
      byId.set(entry.track.id, entry);
      continue;
    }
    const touched = (e: TasteEntry): number => Math.max(e.lastPlayed, e.likedAt ?? 0);
    const winner = touched(entry) >= touched(remote) ? entry : remote;
    byId.set(entry.track.id, {
      ...winner,
      plays: Math.max(entry.plays, remote.plays),
    });
  }
  return trim([...byId.values()]);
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
    if (_entries.length > 0) void queueTasteSave(_entries.map((entry) => ({ ...entry })));
  } catch (error) {
    console.warn("taste profile hydrate failed:", error);
  }
}

export function hydrateTaste(): Promise<void> {
  if (hydrationInFlight) return hydrationInFlight;
  const task = hydrateTasteInner().finally(() => {
    if (hydrationInFlight === task) hydrationInFlight = null;
  });
  hydrationInFlight = task;
  return task;
}

export function flushTasteSaves(): Promise<void> {
  if (tasteSaveTimer) {
    clearTimeout(tasteSaveTimer);
    tasteSaveTimer = null;
  }
  persistLocalNow();
  return saveChain.catch(() => {});
}

export async function reloadTaste(): Promise<void> {
  await saveChain.catch(() => {});
  const stored = await vynl.tasteLoad();
  if (tasteSaveTimer) {
    clearTimeout(tasteSaveTimer);
    tasteSaveTimer = null;
  }
  _entries = trim(stored);
  persistLocalNow();
}

function undismiss(id: string): void {
  if (!id || !_dismissed.has(id)) return;
  const next = new Set(_dismissed);
  next.delete(id);
  _dismissed = next;
  persistDismissed();
}

function upsertTaste(
  track: CatalogueTrack,
  touch: (entry: TasteEntry, now: number, track: CatalogueTrack) => TasteEntry,
  create: (track: CatalogueTrack, now: number) => TasteEntry,
): void {
  track = enrichCatalogueTrack(track);
  if (!track.id) return;
  undismiss(track.id);
  const now = Date.now();
  const existing = _entries.find((entry) => entry.track.id === track.id);
  if (existing) {
    commit(
      _entries.map((entry) => (entry.track.id === track.id ? touch(entry, now, track) : entry)),
    );
    return;
  }
  commit(trim([..._entries, create(track, now)]));
}

export function recordTastePlay(track: CatalogueTrack): void {
  upsertTaste(
    track,
    (entry, now, next) => ({
      ...entry,
      track: mergeTrack(entry.track, next),
      plays: entry.plays + 1,
      lastPlayed: now,
    }),
    (next, now) => ({
      track: next,
      plays: 1,
      lastPlayed: now,
      liked: false,
      likedAt: null,
    }),
  );
}

export function recordTasteInterest(track: CatalogueTrack): void {
  upsertTaste(
    track,
    (entry, now, next) => ({
      ...entry,
      track: mergeTrack(entry.track, next),
      lastPlayed: Math.max(entry.lastPlayed, now),
    }),
    (next, now) => ({
      track: next,
      plays: 0,
      lastPlayed: now,
      liked: false,
      likedAt: null,
    }),
  );
}

export function getTasteLikedIds(): ReadonlySet<string> {
  const ids = new Set<string>();
  for (const entry of _entries) if (entry.liked) ids.add(entry.track.id);
  return ids;
}

export function toggleTasteLike(track: CatalogueTrack): boolean {
  track = enrichCatalogueTrack(track);
  const now = Date.now();
  const existing = _entries.find((entry) => entry.track.id === track.id);
  if (!existing) {
    undismiss(track.id);
    commit(trim([..._entries, { track, plays: 0, lastPlayed: 0, liked: true, likedAt: now }]));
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

export function getTasteSeeds(limit = 6): string[] {
  const now = Date.now();
  const ranked = _entries
    .filter(
      (entry) =>
        (entry.liked || entry.plays > 0 || entry.lastPlayed > 0) && !_dismissed.has(entry.track.id),
    )
    .map((entry) => ({
      id: entry.track.id,
      score: effectiveScore(entry, now),
      lastPlayed: entry.lastPlayed,
      artist: (entry.track.artist || "").trim().toLowerCase(),
    }))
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
    .filter((entry) => (entry.plays > 0 || entry.lastPlayed > 0) && !_dismissed.has(entry.track.id))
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
  let liked = 0;
  let played = 0;
  for (const entry of _entries) {
    if (entry.liked) liked++;
    if (entry.plays > 0) played++;
  }
  return {
    liked,
    played,
    entries: _entries.length,
    dismissed: _dismissed.size,
  };
}

export function dismissTasteTrack(id: string): void {
  if (!id || _dismissed.has(id)) return;
  const next = new Set(_dismissed);
  next.add(id);
  _dismissed =
    next.size > MAX_DISMISSED ? new Set([...next].slice(next.size - MAX_DISMISSED)) : next;
  persistDismissed();
  removeFromCatalogueTaste(id);
}

export function resetTaste(): void {
  _dismissed = new Set();
  persistDismissed();
  commit([]);
}
