import { vynl } from "@lib/api/vynl";
import { t } from "@lib/i18n";
import { toasts } from "@lib/ui/notch";
import { getErrorMessage } from "@lib/util/errors";
import type { UpdateStatus } from "@lib/api/types";

let _status = $state<UpdateStatus | null>(null);
let _checking = $state(false);
let _installing = $state(false);
let _restarting = $state(false);
let _currentVersion = $state<string | null>(null);
let _unlisten: (() => void) | null = null;
let _checkedOnce = false;
let _checkedAt: number | null = null;
let _restartTimer: ReturnType<typeof setTimeout> | null = null;
let _checkTimer: ReturnType<typeof setInterval> | null = null;
let _retryTimer: ReturnType<typeof setTimeout> | null = null;

const RESTART_DELAY_MS = 900;
const RESTART_FALLBACK_MS = 10_000;
const CHECK_INTERVAL_MS = 4 * 60 * 60 * 1000;
const STALE_CHECK_MS = 30 * 60 * 1000;

export function getUpdateCheckedAt(): number | null {
  return _checkedAt;
}

export function getUpdateStatus(): UpdateStatus | null {
  return _status;
}

export function getUpdateChecking(): boolean {
  return _checking;
}

export function getUpdateInstalling(): boolean {
  return _installing;
}

export function getCurrentVersion(): string | null {
  return _currentVersion;
}

export function getUpdateAvailable(): boolean {
  return !!_status?.available && !_status?.downloading && !_status?.ready;
}

function applyStatus(next: UpdateStatus): void {
  _status = next;
  _currentVersion = next.currentVersion || null;
}

function errText(e: unknown): string {
  return getErrorMessage(e, "");
}

function disarmRestart(): void {
  if (_restartTimer !== null) {
    clearTimeout(_restartTimer);
    _restartTimer = null;
  }
  _restarting = false;
}

function armRestart(delay: number): void {
  if (_restartTimer !== null || _restarting) return;
  _installing = true;
  _restartTimer = setTimeout(() => {
    _restartTimer = null;
    _restarting = true;
    void vynl.restartApp().catch((e: unknown) => {
      disarmRestart();
      _installing = false;
      toasts.error(t("update.restartFailed", { error: errText(e) }));
    });
  }, delay);
}

function ensureListener(): void {
  if (_unlisten) return;
  _unlisten = vynl.onUpdateStatus((next) => {
    applyStatus(next);
    if (next.error) {
      disarmRestart();
      _installing = false;
    } else if (next.ready) {
      armRestart(RESTART_FALLBACK_MS);
    }
  });
  import.meta.hot?.dispose(() => {
    _unlisten?.();
    _unlisten = null;
  });
}

function checkIfStale(): void {
  if (_checkedAt && Date.now() - _checkedAt < STALE_CHECK_MS) return;
  void checkForAppUpdate(true, false);
}

export async function initAppUpdate(): Promise<void> {
  ensureListener();
  if (_checkedOnce) return;
  _checkedOnce = true;
  await checkForAppUpdate();
  if (!_checkTimer) {
    _checkTimer = setInterval(() => {
      void checkForAppUpdate(true, false);
    }, CHECK_INTERVAL_MS);
    const onVisible = () => {
      if (document.visibilityState === "visible") checkIfStale();
    };
    const onOnline = () => checkIfStale();
    window.addEventListener("focus", onVisible);
    document.addEventListener("visibilitychange", onVisible);
    window.addEventListener("online", onOnline);
    import.meta.hot?.dispose(() => {
      if (_checkTimer) {
        clearInterval(_checkTimer);
        _checkTimer = null;
      }
      if (_retryTimer) {
        clearTimeout(_retryTimer);
        _retryTimer = null;
      }
      window.removeEventListener("focus", onVisible);
      document.removeEventListener("visibilitychange", onVisible);
      window.removeEventListener("online", onOnline);
    });
  }
}

export async function checkForAppUpdate(force = true, notify = false): Promise<void> {
  if (_checking) return;
  _checking = true;
  let failed = false;
  try {
    const next = await vynl.checkAppUpdate(force);
    applyStatus(next);
    if (next.error) {
      failed = true;
      if (notify) toasts.error(t("update.checkFailed", { error: next.error }));
    } else {
      if (_retryTimer) {
        clearTimeout(_retryTimer);
        _retryTimer = null;
      }
      if (notify && !next.available) toasts.success(t("update.upToDate"));
    }
  } catch (e) {
    failed = true;
    if (notify) toasts.error(t("update.checkFailed", { error: errText(e) }));
  } finally {
    _checking = false;
    _checkedAt = Date.now();
    if (failed && !_retryTimer && !notify) {
      _retryTimer = setTimeout(() => {
        _retryTimer = null;
        void checkForAppUpdate(true, false);
      }, 60_000);
    }
  }
}

export async function installAppUpdate(): Promise<void> {
  if (_installing || _restarting) return;
  _installing = true;
  try {
    await vynl.installAppUpdate();
  } catch (e) {
    disarmRestart();
    _installing = false;
    toasts.error(t("update.checkFailed", { error: errText(e) }));
    if (_status) {
      applyStatus({
        ..._status,
        downloading: false,
        ready: false,
        error: errText(e),
      });
    }
    return;
  }
  disarmRestart();
  armRestart(RESTART_DELAY_MS);
}
