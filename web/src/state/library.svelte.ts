import type { LibraryTrack } from "@lib/api/types";
import { vynl } from "@lib/api/vynl";
import { getErrorMessage } from "@lib/util/errors";

let _library = $state<LibraryTrack[]>([]);
let _libraryError = $state<string | null>(null);
let _listenerReady: Promise<void> | null = null;
let _libraryRevision = 0;
let _refreshPromise: Promise<void> | null = null;
let _libraryLoaded = false;
let _libraryLoadedPromise: Promise<void> | null = null;
let _resolveLibraryLoaded: (() => void) | null = null;
let _libraryLoadedTimeout: ReturnType<typeof setTimeout> | null = null;

function markLibraryLoaded(): void {
  if (_libraryLoaded) return;
  _libraryLoaded = true;
  _resolveLibraryLoaded?.();
  _resolveLibraryLoaded = null;
}

const LIBRARY_LOAD_TIMEOUT_MS = 15_000;

export function whenLibraryLoaded(): Promise<void> {
  if (_libraryLoaded) return Promise.resolve();
  if (!_libraryLoadedPromise) {
    _libraryLoadedPromise = new Promise<void>((resolve) => {
      let settled = false;
      const done = (): void => {
        if (settled) return;
        settled = true;
        if (_libraryLoadedTimeout !== null) {
          clearTimeout(_libraryLoadedTimeout);
          _libraryLoadedTimeout = null;
        }
        resolve();
      };
      _resolveLibraryLoaded = done;
      _libraryLoadedTimeout = setTimeout(done, LIBRARY_LOAD_TIMEOUT_MS);
    });
    void refreshLibrary();
  }
  return _libraryLoadedPromise;
}

function sameTrack(a: LibraryTrack, b: LibraryTrack): boolean {
  return (
    a.id === b.id &&
    a.path === b.path &&
    a.title === b.title &&
    a.artist === b.artist &&
    a.album === b.album &&
    a.year === b.year &&
    a.duration === b.duration &&
    a.cover === b.cover &&
    a.trackNumber === b.trackNumber &&
    a.lyrics === b.lyrics &&
    a.ext === b.ext &&
    a.mtime === b.mtime &&
    a.addedAt === b.addedAt &&
    a.sourceUrl === b.sourceUrl
  );
}

function libraryChanged(next: LibraryTrack[]): boolean {
  if (next.length !== _library.length) return true;
  return next.some((track, index) => {
    const current = _library[index];
    return !current || !sameTrack(track, current);
  });
}

type LibraryListener = (library: LibraryTrack[]) => void;

let _listeners: LibraryListener[] = [];

function notifyLibraryChanged(next: LibraryTrack[]): void {
  if (_listeners.length === 0) return;
  for (const fn of [..._listeners]) {
    try {
      fn(next);
    } catch (e) {
      console.warn("library listener failed:", e);
    }
  }
}

export function onLibraryChanged(fn: LibraryListener): () => void {
  _listeners.push(fn);
  return () => {
    _listeners = _listeners.filter((f) => f !== fn);
  };
}

function applyLibrary(next: LibraryTrack[]): void {
  _library = next;
  _libraryRevision += 1;
  notifyLibraryChanged(next);
}

function startListening(): Promise<void> {
  if (_listenerReady) return _listenerReady;
  _listenerReady = new Promise((resolve) => {
    vynl.onLibraryUpdated((tracks) => {
      markLibraryLoaded();
      if (!libraryChanged(tracks)) return;
      applyLibrary(tracks);
    }, resolve);
  });
  return _listenerReady;
}

export function refreshLibrary(): Promise<void> {
  const listenerReady = startListening();
  if (_refreshPromise) return _refreshPromise;

  const requestRevision = _libraryRevision;
  const promise = (async () => {
    try {
      await listenerReady;
      const tracks = await vynl.getLibrary();
      if (_libraryRevision === requestRevision) {
        _libraryError = null;
        if (libraryChanged(tracks)) applyLibrary(tracks);
      }
    } catch (e) {
      console.warn("refreshLibrary failed:", e);
      if (_libraryRevision === requestRevision) {
        _libraryError = getErrorMessage(e, "");
      }
    } finally {
      _refreshPromise = null;
      markLibraryLoaded();
    }
  })();
  _refreshPromise = promise;
  return promise;
}

export function getLibrary(): LibraryTrack[] {
  return _library;
}

export function getLibraryRevision(): number {
  return _libraryRevision;
}

export function getLibraryError(): string | null {
  return _libraryError;
}
