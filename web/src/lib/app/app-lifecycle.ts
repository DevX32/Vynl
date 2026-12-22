import { attachConsole } from "@tauri-apps/plugin-log";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { vynl } from "@lib/api/vynl";
import { restoreNowPlaying, setPlayHandler } from "@state/now-playing.svelte";
import { initSettings } from "@state/settings.svelte";
import { hydrateTaste } from "@state/taste.svelte";
import { refreshLibrary } from "@state/library.svelte";
import { playTrack } from "@lib/playback/playback.svelte";
import { handleGlobalKey } from "@state/shortcuts.svelte";
import { wasOnboarded } from "./onboarding.svelte";
import { initAppUpdate } from "@state/app-update.svelte";
import { refreshPlaylists } from "@state/playlists.svelte";

const SPLASH_MIN_MS = 800;
const splashReady = Date.now();

export function hideSplash(minMs: number = SPLASH_MIN_MS): void {
  const elapsed = Date.now() - splashReady;
  const wait = Math.max(0, minMs - elapsed);
  setTimeout(() => {
    const splash = document.getElementById("splash");
    if (splash) {
      splash.classList.add("hide");
      setTimeout(() => splash.remove(), 700);
    }
  }, wait);
}

async function bootApp(setOnboarded: (v: boolean) => void): Promise<(() => void) | undefined> {
  setPlayHandler((id, queue) => playTrack(id, queue));
  setOnboarded(wasOnboarded());
  try {
    await initSettings();
    void vynl.rpcUpdate(null).catch(() => {});
    void refreshLibrary().catch((e) => console.warn("library refresh failed:", e));
    await Promise.all([
      refreshPlaylists().catch((e) => console.warn("playlist refresh failed:", e)),
      restoreNowPlaying().catch((e) => console.warn("restore failed:", e)),
    ]);
  } catch (e) {
    console.warn("boot failed", e);
  } finally {
    hideSplash();
  }
  let refreshTimer: ReturnType<typeof setTimeout> | null = null;
  const scheduleRefresh = () => {
    if (refreshTimer) clearTimeout(refreshTimer);
    refreshTimer = setTimeout(() => {
      refreshTimer = null;
      void refreshPlaylists();
      void refreshLibrary();
    }, 800);
  };
  const off = vynl.onDownloadEvent((e) => {
    if (e.type === "finished") scheduleRefresh();
  });
  let offSync: (() => void) | null = null;
  let syncDisposed = false;
  void import("@tauri-apps/api/event")
    .then(({ listen }) =>
      listen("sync:remote-changed", () => {
        if (syncDisposed) return;
        void refreshPlaylists();
        void refreshLibrary();
        void hydrateTaste();
      }).then((unlisten) => {
        if (syncDisposed) unlisten();
        else offSync = unlisten;
      }),
    )
    .catch(() => {});
  void initAppUpdate();
  void hydrateTaste().catch((e) => console.warn("taste hydrate failed", e));
  return () => {
    syncDisposed = true;
    off();
    offSync?.();
    if (refreshTimer) clearTimeout(refreshTimer);
  };
}

export function setupApp(opts: {
  isMini: boolean;
  setOnboarded: (v: boolean) => void;
  onToggleFullscreen: () => void;
}): () => void {
  if (opts.isMini) {
    hideSplash(200);
    return () => {};
  }

  void (async () => {
    const pendingControl = await vynl.peekPendingControlAction().catch(() => null);
    if (pendingControl) return;
    await new Promise<void>((r) => requestAnimationFrame(() => requestAnimationFrame(() => r())));
    await getCurrentWindow()
      .show()
      .catch(() => {});
  })();

  let offConsole: (() => void) | undefined;
  let consoleDisposed = false;
  if (import.meta.env.PROD) {
    void attachConsole().then(
      (off) => {
        if (consoleDisposed) off();
        else offConsole = off;
      },
      () => {},
    );
  }

  window.addEventListener("keydown", handleGlobalKey);
  document.addEventListener("vynl:toggle-fullscreen", opts.onToggleFullscreen);
  let cleanup: (() => void) | undefined;
  let disposeMini: (() => void) | undefined;
  let disposed = false;
  void import("@state/mini-bridge.svelte").then((m) => {
    if (disposed) m.initMiniBridge()();
    else disposeMini = m.initMiniBridge();
  });
  void bootApp(opts.setOnboarded)
    .then((c) => {
      if (disposed) c?.();
      else cleanup = c;
    })
    .catch(console.error);
  return () => {
    disposed = true;
    consoleDisposed = true;
    offConsole?.();
    disposeMini?.();
    cleanup?.();
    setPlayHandler(null);
    window.removeEventListener("keydown", handleGlobalKey);
    document.removeEventListener("vynl:toggle-fullscreen", opts.onToggleFullscreen);
  };
}
