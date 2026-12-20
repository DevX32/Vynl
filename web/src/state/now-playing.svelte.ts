import type { LibraryTrack, NowPlaying } from "@lib/api/types";
import { RPC_THROTTLE } from "@lib/app/constants";
import { moveItem } from "@lib/ui/reorder";
import { shuffle } from "@lib/util/shuffle";
import { vynl } from "@lib/api/vynl";
import { getLibrary, whenLibraryLoaded, onLibraryChanged } from "./library.svelte";
import {
  catalogueIdFromPath,
  getCatalogueRevision,
  getCatalogueTrack,
  getCatalogueTracks,
} from "./catalogue.svelte";
import { recordTastePlay } from "./taste.svelte";
import { recordStatPlay } from "./stats.svelte";
import { isSameSong } from "@lib/util/format";
import type { LoopMode } from "./player.svelte";
import { isJamConnected, isJamHost } from "./listen-together.svelte";

function jamGuestLocked(): boolean {
  return isJamConnected() && !isJamHost();
}

let _state = $state<NowPlaying | null>(null);
let _userQueue = $state<string[]>([]);
let _contextQueue = $state<string[]>([]);
let _contextIndex = $state(0);
let _currentTime = $state(0);
let _shuffleUpcoming = $state<string[]>([]);
let _shuffleScope = $state<string[]>([]);
let _shuffleHistory = $state<string[]>([]);
let _shuffleRedo = $state<string[]>([]);

let saveTimer: ReturnType<typeof setTimeout> | null = null;
const SAVE_DEBOUNCE = 3000;

function writeNowPlaying(): void {
  if (!_state) {
    void vynl.clearNowPlaying().catch((error) => {
      console.warn("clearNowPlaying failed:", error);
    });
    return;
  }
  void vynl
    .saveNowPlaying({
      id: _state.id,
      path: _state.path,
      time: _currentTime,
      queue: [],
      userQueue: _userQueue,
      contextQueue: _contextQueue,
      contextIndex: _contextIndex,
      timestamp: Date.now(),
    })
    .catch((error) => {
      console.warn("saveNowPlaying failed:", error);
    });
}

function persistNowPlaying(): void {
  if (saveTimer) clearTimeout(saveTimer);
  saveTimer = setTimeout(() => {
    saveTimer = null;
    writeNowPlaying();
  }, SAVE_DEBOUNCE);
}

function flushNowPlaying(): void {
  if (saveTimer) {
    clearTimeout(saveTimer);
    saveTimer = null;
  }
  writeNowPlaying();
}

export function checkpointNowPlaying(): void {
  persistNowPlaying();
}

if (typeof window !== "undefined" && !window.location.hash.startsWith("#mini")) {
  const flush = () => flushNowPlaying();
  window.addEventListener("pagehide", flush);
  window.addEventListener("beforeunload", flush);
  import.meta.hot?.dispose(() => {
    window.removeEventListener("pagehide", flush);
    window.removeEventListener("beforeunload", flush);
  });
}

const currentId = $derived(_state?.id ?? null);
const isTrackPlaying = $derived(_state?.playing ?? false);
const currentTime = $derived(_currentTime);

export function getCurrentTrack(): NowPlaying | null {
  return _state;
}
export function getCurrentId(): string | null {
  return currentId;
}
export function getIsTrackPlaying(): boolean {
  return isTrackPlaying;
}
export function getCurrentTime(): number {
  return currentTime;
}

function normPath(p: string): string {
  const s = p
    .replace(/^\\\\\?\\UNC\\/i, "\\\\")
    .replace(/^\\\\\?\\/i, "")
    .replace(/\//g, "\\");
  return s[1] === ":" || s.startsWith("\\\\") ? s.toLowerCase() : s;
}
export function pathIndex(paths: readonly string[], target: string): number {
  const t = normPath(target);
  return paths.findIndex((p) => normPath(p) === t);
}
export function hasPath(paths: readonly string[], target: string): boolean {
  return pathIndex(paths, target) >= 0;
}
export function samePath(a: string, b: string): boolean {
  return normPath(a) === normPath(b);
}

let _librarySource: LibraryTrack[] | null = null;
let _libraryPathMap = new Map<string, LibraryTrack>();
let _catalogueRevision = -1;
let _cataloguePathMap = new Map<string, LibraryTrack>();
let _pathMap = new Map<string, LibraryTrack>();
let _idMap = new Map<string, LibraryTrack>();
let _pathMapDirty = true;

function libraryByPath(): Map<string, LibraryTrack> {
  const library = getLibrary();
  const catalogueRevision = getCatalogueRevision();
  let dirty = _pathMapDirty;

  if (_librarySource !== library) {
    _libraryPathMap = new Map(library.map((track) => [normPath(track.path), track]));
    _librarySource = library;
    dirty = true;
  }

  if (_catalogueRevision !== catalogueRevision) {
    _cataloguePathMap = new Map(getCatalogueTracks().map((track) => [normPath(track.path), track]));
    _catalogueRevision = catalogueRevision;
    dirty = true;
  }

  if (dirty) {
    const next = new Map(_libraryPathMap);
    for (const [path, track] of _cataloguePathMap) next.set(path, track);
    _pathMap = next;
    _idMap = new Map([...next.values()].map((track) => [track.id, track]));
    _pathMapDirty = false;
  }

  return _pathMap;
}

export function findTrackById(id: string | null | undefined): LibraryTrack | null {
  if (!id) return null;
  libraryByPath();
  return _idMap.get(id) ?? getCatalogueTrack(id) ?? null;
}

function findTrackByPath(path: string | null | undefined): LibraryTrack | null {
  if (!path) return null;
  const track = libraryByPath().get(normPath(path));
  if (track) return track;
  const catalogueId = catalogueIdFromPath(path);
  return catalogueId ? getCatalogueTrack(catalogueId) : null;
}

export function matchesCurrentSong(title: string, artist: string, duration: number): boolean {
  const np = _state;
  if (!np) return false;
  return isSameSong({ title, artist, duration }, np);
}

function tracksForPaths(
  paths: readonly string[],
  byPath: Map<string, LibraryTrack>,
  seen: Set<string>,
): LibraryTrack[] {
  const result: LibraryTrack[] = [];
  for (const p of paths) {
    const t = byPath.get(normPath(p));
    if (t && !seen.has(t.id)) {
      seen.add(t.id);
      result.push(t);
    }
  }
  return result;
}

const SHUFFLE_HISTORY_LIMIT = 500;

function shuffled(paths: readonly string[]): string[] {
  return shuffle(paths);
}

function fallbackScope(): string[] {
  if (_shuffleScope.length > 0) return _shuffleScope;
  return getLibrary().map((track) => track.path);
}

function startShuffleSession(
  contextQueue: readonly string[],
  startIndex: number,
  currentPath: string | null = contextQueue[startIndex] ?? null,
): void {
  const byPath = libraryByPath();
  const cur = currentPath ? normPath(currentPath) : null;
  _shuffleScope =
    contextQueue.length > 0 ? [...contextQueue] : getLibrary().map((track) => track.path);
  const seen = new Set<string>();
  const upcoming = _shuffleScope.filter((path) => {
    const n = normPath(path);
    if (n === cur || seen.has(n)) return false;
    if (!byPath.has(n)) return false;
    seen.add(n);
    return true;
  });

  _shuffleUpcoming = shuffled(upcoming);
  _shuffleHistory = currentPath ? [currentPath] : [];
  _shuffleRedo = [];
}

function refillShuffleSession(currentPath: string | null): void {
  const byPath = libraryByPath();
  const cur = currentPath ? normPath(currentPath) : null;
  const queued = new Set(_userQueue.map(normPath));
  const seen = new Set<string>();
  const candidates = _shuffleScope.filter((path) => {
    const n = normPath(path);
    if (n === cur || seen.has(n)) return false;
    if (!byPath.has(n)) return false;
    seen.add(n);
    return true;
  });

  _shuffleUpcoming = shuffled(candidates);
  if (
    _shuffleUpcoming.length === 0 &&
    currentPath &&
    !queued.has(cur!) &&
    hasPath(_shuffleScope, currentPath) &&
    byPath.has(normPath(currentPath))
  ) {
    _shuffleUpcoming = [currentPath];
  }
}

function takeShufflePath(currentPath: string | null, loop: LoopMode): string | null {
  const scope = new Set(_shuffleScope.map(normPath));
  const byPath = libraryByPath();
  _shuffleUpcoming = _shuffleUpcoming.filter(
    (path) => scope.has(normPath(path)) && byPath.has(normPath(path)),
  );

  if (_shuffleUpcoming.length === 0 && loop === "all") {
    refillShuffleSession(currentPath);
    _shuffleUpcoming = _shuffleUpcoming.filter(
      (path) => scope.has(normPath(path)) && byPath.has(normPath(path)),
    );
  }

  const path = _shuffleUpcoming[0] ?? null;
  if (path) _shuffleUpcoming = _shuffleUpcoming.slice(1);
  return path;
}

export function recordShuffleTrack(path: string): void {
  const t = normPath(path);
  _shuffleUpcoming = _shuffleUpcoming.filter((queued) => normPath(queued) !== t);

  if (_shuffleRedo[0] && normPath(_shuffleRedo[0]) === t) {
    _shuffleRedo = _shuffleRedo.slice(1);
    return;
  }

  _shuffleRedo = [];
  const last = _shuffleHistory[_shuffleHistory.length - 1];
  if (!last || normPath(last) !== t) {
    _shuffleHistory = [..._shuffleHistory, path].slice(-SHUFFLE_HISTORY_LIMIT);
  }
}

export function resetShuffleForMode(): void {
  startShuffleSession(_contextQueue, _contextIndex, _state?.path ?? null);
}

export function getContextQueueTracks(): LibraryTrack[] {
  const seen = new Set<string>();
  return tracksForPaths(_contextQueue, libraryByPath(), seen);
}

export function getUserQueue(): LibraryTrack[] {
  const seen = new Set<string>();
  return tracksForPaths(_userQueue, libraryByPath(), seen);
}

export function getContextUpcoming(shuffle = false, loop: LoopMode = "off"): LibraryTrack[] {
  const byPath = libraryByPath();
  const seen = new Set<string>();
  if (currentId) seen.add(currentId);
  if (loop === "one") {
    return [];
  }
  tracksForPaths(_userQueue, byPath, seen);
  if (shuffle) {
    const upcoming = tracksForPaths(_shuffleUpcoming, byPath, seen);
    if (upcoming.length > 0) return upcoming;
    if (loop !== "all") return [];
    const scope = _contextQueue.length > 0 ? _contextQueue : _shuffleScope;
    return tracksForPaths(scope, byPath, seen);
  }
  if (loop === "all" && _contextQueue.length === 0) {
    return tracksForPaths(fallbackScope(), byPath, seen);
  }
  return tracksForPaths(_contextQueue.slice(_contextIndex + 1), byPath, seen);
}

let seekHandler: ((time: number) => void) | null = null;
let playHandler: ((id: string, queue?: string[]) => void) | null = null;

export function setContextQueue(
  paths: string[],
  startIndex: number,
  currentPath?: string,
  keepSession = false,
): void {
  _contextQueue = [...paths];
  _contextIndex = startIndex;
  if (!keepSession) {
    startShuffleSession(_contextQueue, startIndex, currentPath);
  } else {
    const keep = new Set(paths.map(normPath));
    _shuffleScope = _shuffleScope.filter((p) => keep.has(normPath(p)));
    _shuffleUpcoming = _shuffleUpcoming.filter((p) => keep.has(normPath(p)));
    _shuffleHistory = _shuffleHistory.filter((p) => keep.has(normPath(p)));
    _shuffleRedo = _shuffleRedo.filter((p) => keep.has(normPath(p)));
  }
}

let lastRpc = 0;

function rpcCover(
  cover: string | null,
  sourceUrl: string | null | undefined,
  coverUrl?: string | null,
): string | null {
  if (cover && /^https?:\/\//i.test(cover)) return cover;
  if (coverUrl && /^https?:\/\//i.test(coverUrl)) return coverUrl;
  const raw = sourceUrl?.trim();
  if (!raw) return cover;
  try {
    const u = new URL(raw);
    const host = u.hostname.toLowerCase().replace(/^www\./, "");
    let id = "";
    if (host === "youtu.be") id = u.pathname.split("/").filter(Boolean)[0] ?? "";
    else if (host.endsWith("youtube.com")) {
      id = u.searchParams.get("v") ?? "";
      if (!id) {
        const parts = u.pathname.split("/").filter(Boolean);
        if (parts[0] === "shorts" || parts[0] === "embed" || parts[0] === "v") id = parts[1] ?? "";
      }
    }
    if (/^[A-Za-z0-9_-]{6,20}$/.test(id)) {
      const cat = getCatalogueTrack(id);
      if (cat?.cover && /^https?:\/\//i.test(cat.cover)) return cat.cover;
      return `https://i.ytimg.com/vi/${id}/hqdefault.jpg`;
    }
  } catch {}
  return cover;
}

function syncRpc(force = false): void {
  const now = Date.now();
  if (!force && now - lastRpc < RPC_THROTTLE) return;
  lastRpc = now;
  if (!_state || !_state.playing) {
    void vynl.rpcUpdate(null).catch((error) => {
      console.warn("rpcUpdate clear failed:", error);
    });
    return;
  }
  void vynl
    .rpcUpdate({
      id: _state.id,
      title: _state.title,
      artist: _state.artist,
      album: _state.album,
      duration: _state.duration,
      time: _currentTime,
      playing: _state.playing,
      cover: rpcCover(_state.cover, _state.sourceUrl, _state.coverUrl),
      sourceUrl: _state.sourceUrl ?? null,
    })
    .catch((error) => {
      console.warn("rpcUpdate failed:", error);
    });
}

export function nowPlayingFromTrack(track: LibraryTrack, time = 0): NowPlaying {
  return {
    id: track.id,
    title: track.title,
    artist: track.artist,
    album: track.album,
    year: track.year,
    duration: track.duration,
    path: track.path,
    trackNumber: track.trackNumber,
    time,
    playing: false,
    lyrics: track.lyrics ?? null,
    cover: track.cover ?? null,
    sourceUrl: track.sourceUrl ?? null,
    coverUrl: track.coverUrl ?? null,
  };
}

let _playToken = $state(0);
let _statWatch: { id: string; at: number; seconds: number; last: number } | null = null;
let _pendingRestoreSeek: number | null = null;
const STAT_COUNT_SEC = 30;

export function consumePendingRestoreSeek(id: string): number | undefined {
  if (_pendingRestoreSeek !== null && _state?.id === id) {
    const t = _pendingRestoreSeek;
    _pendingRestoreSeek = null;
    return t > 0 ? t : undefined;
  }
  _pendingRestoreSeek = null;
  return undefined;
}

export function getPlayToken(): number {
  return _playToken;
}

function advanceStat(time: number, fromSeek = false): void {
  const watch = _statWatch;
  if (!watch || !_state || _state.id !== watch.id) return;
  const delta = time - watch.last;
  watch.last = time;
  if (!fromSeek && _state.playing && delta > 0 && delta <= 2.5) watch.seconds += delta;
  const dur = _state.duration;
  const threshold = dur > 0 && dur < STAT_COUNT_SEC ? Math.max(1, dur * 0.8) : STAT_COUNT_SEC;
  if (watch.seconds < threshold) return;
  _statWatch = null;
  recordStatPlay(_state, watch.at, watch.seconds * 1000);
}

export function setNowPlaying(t: NowPlaying, opts: { skipTaste?: boolean } = {}): void {
  const sameTrack = _state?.id === t.id;
  _state = t;
  _currentTime = t.time;
  _playToken += 1;
  if (!sameTrack) {
    _statWatch =
      !opts.skipTaste && t.time < 1 ? { id: t.id, at: Date.now(), seconds: 0, last: t.time } : null;
  } else if (!opts.skipTaste && t.time < 1) {
    _statWatch = { id: t.id, at: Date.now(), seconds: 0, last: t.time };
  }
  if (!opts.skipTaste && t.time < 1) {
    const catalogueId = catalogueIdFromPath(t.path);
    if (catalogueId) {
      recordTastePlay({
        id: catalogueId,
        title: t.title,
        artist: t.artist,
        artists: [{ name: t.artist, id: null }],
        album: t.album ? { name: t.album, id: null } : null,
        duration: t.duration > 0 ? t.duration : null,
        cover: t.cover,
        explicit: false,
      });
    }
  }
  syncRpc(true);
  persistNowPlaying();
}

let _seekDragging = $state(false);
let _seekVersion = $state(0);

export function setSeekDragging(v: boolean): void {
  _seekDragging = v;
}

export function isSeekDragging(): boolean {
  return _seekDragging;
}

export function getSeekVersion(): number {
  return _seekVersion;
}

export function getUserQueuePaths(): string[] {
  return _userQueue;
}

export function getContextQueuePaths(): string[] {
  return _contextQueue;
}

export function getContextIndex(): number {
  return _contextIndex;
}

export function setDragTime(time: number): void {
  if (!_state) return;
  _currentTime = time;
  _seekVersion += 1;
}

export function updateTime(time: number, forcePersist = false): void {
  if (!_state) return;
  const seeked = forcePersist || Math.abs(time - _currentTime) > 2;
  _currentTime = time;
  if (seeked) {
    syncRpc(true);
    persistNowPlaying();
  }
  if (!_seekDragging) advanceStat(time, seeked);
}

export function updatePlaying(playing: boolean): void {
  if (!_state || _state.playing === playing) return;
  _state = { ..._state, playing };
  syncRpc(true);
  persistNowPlaying();
}

export function patchNowPlaying(
  patch: Partial<
    Pick<
      NowPlaying,
      "id" | "path" | "sourceUrl" | "cover" | "lyrics" | "title" | "artist" | "album" | "duration"
    >
  >,
): void {
  if (!_state) return;
  const changed = (Object.keys(patch) as (keyof typeof patch)[]).some(
    (k) => _state![k] !== patch[k],
  );
  if (!changed) return;
  _state = { ..._state, ...patch };
  syncRpc(true);
  persistNowPlaying();
}

export function setSeekHandler(fn: ((time: number) => void) | null): void {
  seekHandler = fn;
}

export function seekTo(time: number): void {
  seekHandler?.(time);
}

export function setPlayHandler(fn: ((id: string, queue?: string[]) => void) | null): void {
  playHandler = fn;
}

export function requestPlay(id: string, queue?: string[]): void {
  playHandler?.(id, queue);
}

function refreshQueues(): void {
  const byPath = libraryByPath();

  let changed = false;

  const userQueue = _userQueue.filter((path) => byPath.has(normPath(path)));
  if (userQueue.length !== _userQueue.length) {
    _userQueue = userQueue;
    changed = true;
  }

  const contextQueue = _contextQueue.filter((path) => byPath.has(normPath(path)));
  if (contextQueue.length !== _contextQueue.length) {
    _contextQueue = contextQueue;
    changed = true;
  }

  const scope = _shuffleScope.filter((path) => byPath.has(normPath(path)));
  if (scope.length !== _shuffleScope.length) _shuffleScope = scope;
  const scopePaths = new Set(scope.map(normPath));
  const upcoming = _shuffleUpcoming.filter(
    (path) => byPath.has(normPath(path)) && scopePaths.has(normPath(path)),
  );
  if (upcoming.length !== _shuffleUpcoming.length) {
    _shuffleUpcoming = upcoming;
    changed = true;
  }

  const history = _shuffleHistory.filter((path) => byPath.has(normPath(path)));
  if (history.length !== _shuffleHistory.length) {
    _shuffleHistory = history;
    changed = true;
  }

  const redo = _shuffleRedo.filter((path) => byPath.has(normPath(path)));
  if (redo.length !== _shuffleRedo.length) {
    _shuffleRedo = redo;
    changed = true;
  }

  if (contextQueue.length > 0) {
    const currentPath = _state?.path ?? null;
    const at = currentPath ? pathIndex(contextQueue, currentPath) : -1;
    const next = at >= 0 ? at : Math.max(0, Math.min(_contextIndex, contextQueue.length - 1));
    if (next !== _contextIndex) {
      _contextIndex = next;
      changed = true;
    }
  } else if (_contextIndex !== 0) {
    _contextIndex = 0;
    changed = true;
  }

  if (changed) persistNowPlaying();
}

onLibraryChanged(() => {
  refreshQueues();
});

export function addToQueue(path: string): void {
  if (jamGuestLocked()) return;
  if (!hasPath(_userQueue, path)) {
    _userQueue = [..._userQueue, path];
    persistNowPlaying();
  }
}

export function addToQueueFront(path: string): void {
  if (jamGuestLocked()) return;
  if (!hasPath(_userQueue, path)) {
    _userQueue = [path, ..._userQueue];
    persistNowPlaying();
  }
}

export function removeFromUserQueue(path: string): void {
  const idx = pathIndex(_userQueue, path);
  if (idx < 0) return;
  const next = [..._userQueue];
  next.splice(idx, 1);
  _userQueue = next;
  persistNowPlaying();
}

function findContextSlot(path: string): number {
  const t = normPath(path);
  const after = _contextQueue.findIndex((p, i) => i > _contextIndex && normPath(p) === t);
  if (after >= 0) return after;
  return _contextQueue.findIndex((p, i) => i < _contextIndex && normPath(p) === t);
}

export function removeFromContextQueue(path: string): void {
  const idx = findContextSlot(path);
  const t = normPath(path);
  const inUpcoming = _shuffleUpcoming.some((p) => normPath(p) === t);
  if (idx < 0 && !inUpcoming) return;

  if (idx >= 0) {
    const next = [..._contextQueue];
    next.splice(idx, 1);
    _contextQueue = next;
    if (idx < _contextIndex) _contextIndex -= 1;
    persistNowPlaying();
  }
  if (inUpcoming) {
    _shuffleUpcoming = _shuffleUpcoming.filter((queued) => normPath(queued) !== t);
  }
}

export function reorderUserQueue(fromPath: string, toPath: string): void {
  const from = pathIndex(_userQueue, fromPath);
  const to = pathIndex(_userQueue, toPath);
  if (from === to || from < 0 || to < 0) return;
  _userQueue = moveItem(_userQueue, from, to);
  persistNowPlaying();
}

export function reorderContextQueue(fromPath: string, toPath: string): void {
  const shuffleFrom = pathIndex(_shuffleUpcoming, fromPath);
  const shuffleTo = pathIndex(_shuffleUpcoming, toPath);
  if (shuffleFrom >= 0 && shuffleTo >= 0 && shuffleFrom !== shuffleTo) {
    _shuffleUpcoming = moveItem(_shuffleUpcoming, shuffleFrom, shuffleTo);
  }

  const from = findContextSlot(fromPath);
  const to = findContextSlot(toPath);
  if (from === to || from < 0 || to < 0) return;

  const currentIndex = _contextIndex;
  _contextQueue = moveItem(_contextQueue, from, to);
  _contextIndex =
    from < currentIndex
      ? to < currentIndex
        ? currentIndex
        : currentIndex - 1
      : to < currentIndex
        ? currentIndex + 1
        : currentIndex;
  persistNowPlaying();
}

export function pickNextId(
  userQueue: readonly string[],
  contextQueue: readonly string[],
  contextIndex: number,
  currentId: string | null,
  shuffle: boolean,
  loop: LoopMode,
): string | null {
  const byPath = libraryByPath();
  const trackAt = (path: string): LibraryTrack | undefined => byPath.get(normPath(path));

  if (loop === "one" && currentId) {
    return currentId;
  }

  if (shuffle) {
    const queuedPath = userQueue.find((path) => trackAt(path) !== undefined);
    if (queuedPath) {
      return trackAt(queuedPath)?.id ?? null;
    }

    _shuffleRedo = _shuffleRedo.filter((path) => trackAt(path) !== undefined);
    const redoPath = _shuffleRedo[0];
    if (redoPath) {
      return trackAt(redoPath)?.id ?? null;
    }

    const currentPath = findTrackById(currentId)?.path ?? null;
    const path = takeShufflePath(currentPath, loop);
    if (!path) return null;
    return trackAt(path)?.id ?? null;
  }

  const queuedPath = userQueue.find((path) => trackAt(path) !== undefined);
  if (queuedPath) {
    return trackAt(queuedPath)?.id ?? null;
  }

  const scope = contextQueue.length > 0 ? contextQueue : fallbackScope();
  const total = scope.length;
  if (total === 0) return null;

  const currentPath = findTrackById(currentId)?.path ?? null;

  if (contextQueue.length === 0) {
    if (loop !== "all") return null;
    for (const path of scope) {
      if (path === currentPath && total > 1) continue;
      const track = trackAt(path);
      if (track) return track.id;
    }
    return null;
  }

  const start = Math.min(Math.max(0, contextIndex), total - 1);
  if (loop === "all" && total === 1) {
    return trackAt(scope[0])?.id ?? null;
  }
  const stop = loop === "all" ? start + total : total;
  for (let i = start + 1; i < stop; i += 1) {
    const idx = i % total;
    if (idx === start && total > 1) continue;
    const track = trackAt(scope[idx]);
    if (track) return track.id;
  }
  return null;
}

export function peekNextId(
  userQueue: readonly string[],
  contextQueue: readonly string[],
  contextIndex: number,
  currentId: string | null,
  shuffle: boolean,
  loop: LoopMode,
): string | null {
  const byPath = libraryByPath();
  const trackAt = (path: string): LibraryTrack | undefined => byPath.get(normPath(path));

  if (loop === "one" && currentId) return currentId;

  if (shuffle) {
    const queued = userQueue.find((path) => trackAt(path) !== undefined);
    if (queued) return trackAt(queued)?.id ?? null;
    const redo = _shuffleRedo.find((path) => trackAt(path) !== undefined);
    if (redo) return trackAt(redo)?.id ?? null;
    const upcoming = _shuffleUpcoming.find((path) => trackAt(path) !== undefined);
    if (upcoming) return trackAt(upcoming)?.id ?? null;
    if (loop !== "all") return null;
    const scope = _contextQueue.length > 0 ? _contextQueue : _shuffleScope;
    const currentPath = findTrackById(currentId)?.path ?? null;
    for (const path of scope) {
      if (path === currentPath) continue;
      const track = trackAt(path);
      if (track) return track.id;
    }
    return null;
  }

  const queued = userQueue.find((path) => trackAt(path) !== undefined);
  if (queued) return trackAt(queued)?.id ?? null;

  const scope = contextQueue.length > 0 ? contextQueue : fallbackScope();
  const total = scope.length;
  if (total === 0) return null;

  if (contextQueue.length === 0) {
    if (loop !== "all") return null;
    const currentPath = findTrackById(currentId)?.path ?? null;
    for (const path of scope) {
      if (path === currentPath && total > 1) continue;
      const track = trackAt(path);
      if (track) return track.id;
    }
    return null;
  }

  const start = Math.min(Math.max(0, contextIndex), total - 1);
  if (loop === "all" && total === 1) {
    return trackAt(scope[0])?.id ?? null;
  }
  const stop = loop === "all" ? start + total : total;
  for (let i = start + 1; i < stop; i += 1) {
    const idx = i % total;
    if (idx === start && total > 1) continue;
    const track = trackAt(scope[idx]);
    if (track) return track.id;
  }
  return null;
}

export function peekPrevId(
  currentId: string | null,
  contextQueue: readonly string[],
  contextIndex: number,
  shuffle: boolean,
  loop: LoopMode,
): string | null {
  const byPath = libraryByPath();
  const trackAt = (path: string): LibraryTrack | undefined => byPath.get(normPath(path));

  if (shuffle) {
    const currentPath = findTrackById(currentId)?.path;
    if (!currentPath) return null;
    const history = _shuffleHistory.filter((path) => trackAt(path) !== undefined);
    const walked =
      history[history.length - 1] === currentPath ? history : [...history, currentPath];
    if (walked.length <= 1) return null;
    const previousPath = walked[walked.length - 2];
    return trackAt(previousPath)?.id ?? null;
  }

  const total = contextQueue.length;
  if (total === 0) return null;

  const start = Math.min(Math.max(0, contextIndex), total - 1);
  const span = loop === "all" ? total : start;
  for (let step = 1; step <= span; step += 1) {
    const idx = (((start - step) % total) + total) % total;
    if (idx === start && total > 1) continue;
    const track = trackAt(contextQueue[idx]);
    if (track) return track.id;
  }
  return null;
}

export function pickPrevId(
  currentId: string | null,
  contextQueue: readonly string[],
  contextIndex: number,
  shuffle: boolean,
  loop: LoopMode,
): string | null {
  const byPath = libraryByPath();
  const trackAt = (path: string): LibraryTrack | undefined => byPath.get(normPath(path));

  if (shuffle) {
    const currentPath = findTrackById(currentId)?.path;
    if (!currentPath) return null;
    _shuffleHistory = _shuffleHistory.filter((path) => trackAt(path) !== undefined);
    if (_shuffleHistory[_shuffleHistory.length - 1] !== currentPath) {
      _shuffleHistory = [..._shuffleHistory, currentPath].slice(-SHUFFLE_HISTORY_LIMIT);
    }
    if (_shuffleHistory.length <= 1) return null;

    _shuffleHistory = _shuffleHistory.slice(0, -1);
    const previousPath = _shuffleHistory[_shuffleHistory.length - 1];
    _shuffleRedo = [currentPath, ..._shuffleRedo].slice(0, SHUFFLE_HISTORY_LIMIT);
    return trackAt(previousPath)?.id ?? null;
  }

  const total = contextQueue.length;
  if (total === 0) return null;

  const start = Math.min(Math.max(0, contextIndex), total - 1);
  const span = loop === "all" ? total : start;
  for (let step = 1; step <= span; step += 1) {
    const idx = (((start - step) % total) + total) % total;
    if (idx === start && total > 1) continue;
    const track = trackAt(contextQueue[idx]);
    if (track) return track.id;
  }
  return null;
}

export function advanceContextIndex(newTrackId: string): void {
  const track = findTrackById(newTrackId);
  if (!track) return;
  const idx = pathIndex(_contextQueue, track.path);
  if (idx >= 0) {
    _contextIndex = idx;
  }
}

export function clearNowPlaying(): void {
  _state = null;
  _currentTime = 0;
  _statWatch = null;
  flushNowPlaying();
}

export function clearUserQueue(): void {
  if (_userQueue.length === 0) return;
  _userQueue = [];
  persistNowPlaying();
}

export async function restoreNowPlaying(): Promise<{
  id: string;
  queue: string[];
} | null> {
  const saved = await vynl.loadNowPlaying().catch((error) => {
    console.warn("restoreNowPlaying load failed:", error);
    return null;
  });
  if (!saved) return null;
  await whenLibraryLoaded();
  const track = findTrackById(saved.id) ?? findTrackByPath(saved.path);
  if (!track) {
    if (getLibrary().length > 0 || getCatalogueTracks().length > 0) {
      void vynl.clearNowPlaying().catch((error) => {
        console.warn("clearNowPlaying stale restore failed:", error);
      });
    }
    return null;
  }
  setSeekDragging(false);
  const savedTime =
    Number.isFinite(saved.time) && (saved.time as number) >= 0
      ? Math.min(saved.time as number, track.duration > 0 ? track.duration : Number.MAX_VALUE)
      : 0;
  setNowPlaying(nowPlayingFromTrack(track, savedTime), { skipTaste: true });
  if (saved.userQueue && saved.userQueue.length > 0) {
    _userQueue = saved.userQueue.filter((p): p is string => typeof p === "string");
  }
  if (saved.contextQueue && saved.contextQueue.length > 0) {
    _contextQueue = saved.contextQueue.filter((p): p is string => typeof p === "string");
    const maxIdx = _contextQueue.length - 1;
    const idx = saved.contextIndex;
    _contextIndex =
      typeof idx === "number" && Number.isFinite(idx)
        ? Math.min(Math.max(0, Math.floor(idx)), maxIdx)
        : 0;
  } else if (saved.queue && saved.queue.length > 0) {
    _contextQueue = saved.queue.filter((p): p is string => typeof p === "string");
    _contextIndex = 0;
  }
  refreshQueues();
  startShuffleSession(_contextQueue, _contextIndex, saved.path);
  if (savedTime > 0) _pendingRestoreSeek = savedTime;
  return { id: track.id, queue: saved.queue };
}
