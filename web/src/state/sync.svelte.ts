import { vynl } from "@lib/api/vynl";
import type { SyncStatus } from "@lib/api/types";

let _status = $state<SyncStatus>({
  signedIn: false,
  email: null,
  userId: null,
  lastSyncedAt: null,
  lastError: null,
  pending: false,
});
let _loaded = $state(false);
let _syncing = $state(false);

export function getSyncStatus(): SyncStatus {
  return _status;
}

export function isSyncStatusLoaded(): boolean {
  return _loaded;
}

export function isCloudSyncing(): boolean {
  return _syncing;
}

export function setSyncStatus(next: SyncStatus): void {
  const wasSignedIn = _status.signedIn;
  _status = next;
  _loaded = true;
  if (next.signedIn && !wasSignedIn) startCloudSyncPolling();
  if (!next.signedIn && wasSignedIn) stopCloudSyncPolling();
}

export async function refreshSyncStatus(): Promise<SyncStatus> {
  const next = await vynl.syncStatus();
  setSyncStatus(next);
  return next;
}

let _pushTimer: ReturnType<typeof setTimeout> | null = null;
let _pushing = false;
let _pushQueued = false;
let _syncingNow = false;
let _retryTimer: ReturnType<typeof setTimeout> | null = null;
let _pollTimer: ReturnType<typeof setInterval> | null = null;
let _retryDelay = 5000;
const RETRY_MAX = 120000;
const POLL_MS = 30000;

function updateSyncing(): void {
  _syncing = _pushing || _syncingNow;
}

function clearRetry(): void {
  if (_retryTimer) clearTimeout(_retryTimer);
  _retryTimer = null;
  _retryDelay = 5000;
}

function scheduleRetry(): void {
  if (!_status.signedIn || !navigator.onLine) return;
  if (_retryTimer) return;
  _retryTimer = setTimeout(() => {
    _retryTimer = null;
    if (!_status.signedIn || !navigator.onLine) return;
    if (_status.pending || _status.lastError) flushCloudSyncPush();
  }, _retryDelay);
  _retryDelay = Math.min(RETRY_MAX, Math.floor(_retryDelay * 1.8));
}

let _pendingParts = { settings: false, playlists: false, taste: false };
function markPendingParts(parts?: { settings?: boolean; playlists?: boolean; taste?: boolean }) {
  if (!parts) {
    _pendingParts.settings = _pendingParts.playlists = _pendingParts.taste = true;
    return;
  }
  if (parts.settings) _pendingParts.settings = true;
  if (parts.playlists) _pendingParts.playlists = true;
  if (parts.taste) _pendingParts.taste = true;
}

async function runCloudSyncPush(): Promise<void> {
  if (!_status.signedIn) return;
  if (_pushing) {
    _pushQueued = true;
    return;
  }
  if (!navigator.onLine) {
    _status = {
      ..._status,
      pending: true,
      lastError: _status.lastError ?? "Offline",
    };
    scheduleRetry();
    return;
  }
  _pushing = true;
  updateSyncing();
  try {
    await vynl.syncPush();
    _pendingParts = { settings: false, playlists: false, taste: false };
    clearRetry();
  } catch (e) {
    const msg = e instanceof Error ? e.message : String(e);
    if (msg.includes("Conflict:")) {
      _status = { ..._status, pending: true, lastError: msg };
      void vynl
        .syncPull()
        .then(() => refreshSyncStatus())
        .catch(() => {});
    } else {
      console.warn("[sync] cloud push failed", e);
      _status = { ..._status, pending: true, lastError: msg };
      scheduleRetry();
    }
  } finally {
    await refreshSyncStatus().catch(() => {});
    _pushing = false;
    updateSyncing();
    if (_pushQueued) {
      _pushQueued = false;
      void runCloudSyncPush();
    }
  }
}

export function scheduleCloudSyncPush(
  delay = 4000,
  parts?: { settings?: boolean; playlists?: boolean; taste?: boolean },
): void {
  if (!_status.signedIn) return;
  markPendingParts(parts);
  void vynl.markSyncDirty(parts).catch(() => {});
  if (_pushTimer) clearTimeout(_pushTimer);
  _pushTimer = setTimeout(() => {
    _pushTimer = null;
    void runCloudSyncPush();
  }, delay);
}

export function flushCloudSyncPush(): void {
  if (_pushTimer !== null) {
    clearTimeout(_pushTimer);
    _pushTimer = null;
  }
  if (!_status.signedIn) return;
  if (_pushing) {
    _pushQueued = true;
    return;
  }
  void runCloudSyncPush();
}

export function retryPendingSync(): void {
  if (!_status.signedIn || !navigator.onLine) return;
  if (!_status.pending && !_status.lastError) return;
  clearRetry();
  flushCloudSyncPush();
}

export async function runCloudSyncNow(): Promise<void> {
  if (_pushing || _syncingNow) return;
  _syncingNow = true;
  updateSyncing();
  try {
    await vynl.syncNow();
    clearRetry();
    await refreshSyncStatus();
  } finally {
    _syncingNow = false;
    updateSyncing();
  }
}

let _pollInFlight = false;
export async function pollCloudSync(): Promise<void> {
  if (!_status.signedIn || !navigator.onLine || _pollInFlight || _pushing || _syncingNow) return;
  if (document.visibilityState === "hidden") return;
  _pollInFlight = true;
  try {
    await vynl.syncPull();
    await refreshSyncStatus();
  } catch {
  } finally {
    _pollInFlight = false;
  }
}

export function startCloudSyncPolling(): void {
  stopCloudSyncPolling();
  _pollTimer = setInterval(() => {
    void pollCloudSync();
  }, POLL_MS);
  document.addEventListener("visibilitychange", onSyncVisibility);
  window.addEventListener("focus", onSyncFocus);
  window.addEventListener("online", onSyncOnline);
}

export function stopCloudSyncPolling(): void {
  if (_pollTimer) clearInterval(_pollTimer);
  _pollTimer = null;
  document.removeEventListener("visibilitychange", onSyncVisibility);
  window.removeEventListener("focus", onSyncFocus);
  window.removeEventListener("online", onSyncOnline);
}

function onSyncVisibility(): void {
  if (document.visibilityState === "visible") {
    retryPendingSync();
    void pollCloudSync();
  }
}
function onSyncFocus(): void {
  retryPendingSync();
  void pollCloudSync();
}
function onSyncOnline(): void {
  retryPendingSync();
  void pollCloudSync();
}
