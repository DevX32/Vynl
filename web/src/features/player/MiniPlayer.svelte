<script lang="ts">
  import { onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { vynl } from "@lib/api/vynl";
  import { applyAccentColor } from "@lib/util/color";
  import { applyTheme, THEME_STORAGE_KEY } from "@lib/app/theme";
  import { sendMiniCommand, sendMiniClosed } from "@lib/app/mini-sync";
  import { isInstrumental, toLyricLines } from "@lib/lyrics/parse";
  import type { LyricLine } from "@lib/lyrics/parse";
  import type { MiniSyncState } from "@lib/api/types";
  import MiniPlayerDisplay from "./mini/MiniPlayerDisplay.svelte";
  import MiniPlayerSeekRing from "./mini/MiniPlayerSeekRing.svelte";
  import MiniPlayerActions from "./mini/MiniPlayerActions.svelte";
  import { mountMiniPlayer } from "./mini/mini-player-logic";
  import { createSeekController } from "./mini/mini-player-seek";
  import {
    ACCENT_KEY,
    MUTED_KEY,
    VOL_IDLE_MS,
    VOLUME_KEY,
    activeLyricIndex,
    loadMuted,
    loadVolume,
  } from "./mini/mini-player-logic";

  const win = getCurrentWindow();

  let track = $state<MiniSyncState["track"]>(null);
  let playing = $state(false);
  let shuffle = $state(false);
  let loopMode = $state<"off" | "all" | "one">("off");
  let lyricsOpen = $state(false);
  let lyricLines = $state<LyricLine[]>([]);
  let lyricsTrackPath = "";
  let lyricsLoaded = $state(false);
  let time = $state(0);
  let smoothTime = $state(0);
  let previewTime = $state(0);
  let duration = $state(0);
  let raf = 0;
  let seeking = $state(false);
  let showVol = $state(false);
  let menuOpen = $state(false);
  let ringAnim = 0;

  let smoothAnchor = 0;
  let smoothAt = 0;
  let smoothRate = 1;

  function anchorSmooth(value: number, now = performance.now()): void {
    smoothAnchor = value;
    smoothAt = now;
    smoothRate = 1;
    smoothTime = value;
  }

  let volume = $state(loadVolume());
  let muted = $state(loadMuted());

  function syncVolumeFromStorage(): void {
    volume = loadVolume();
    muted = loadMuted();
  }

  function syncAccentFromStorage(): void {
    const hex = localStorage.getItem(ACCENT_KEY);
    if (hex) applyAccentColor(hex, false);
  }

  function syncThemeFromStorage(): void {
    const id = localStorage.getItem(THEME_STORAGE_KEY);
    if (id) applyTheme(id, false);
  }

  function setVolume(ratio: number): void {
    const next = Math.min(1, Math.max(0, ratio));
    volume = next;
    muted = next === 0 ? loadMuted() : false;
    localStorage.setItem(VOLUME_KEY, String(next));
    if (next > 0) localStorage.setItem(MUTED_KEY, "0");
    sendMiniCommand({ type: "volume", value: next });
  }

  function onWheel(e: WheelEvent): void {
    if (!showVol || e.deltaY === 0) return;
    e.preventDefault();
    setVolume(volume - e.deltaY * 0.0016);
    armVolTimer();
  }

  function toggleMute(): void {
    muted = !muted;
    localStorage.setItem(MUTED_KEY, muted ? "1" : "0");
    sendMiniCommand({ type: "toggleMute" });
  }

  async function loadMiniLyrics(next: MiniSyncState["track"]): Promise<void> {
    const path = next?.path ?? "";
    if (path === lyricsTrackPath) return;
    lyricsTrackPath = path;
    lyricLines = [];
    lyricsLoaded = false;
    if (!next) {
      lyricsLoaded = true;
      return;
    }
    const local = await vynl.lyricsLocal(path).catch(() => null);
    if (lyricsTrackPath !== path) return;
    let res = local;
    if (!res) {
      res = await vynl
        .lyricsFetch({
          title: next.title,
          artist: next.artist,
          album: next.album,
          duration: next.duration,
        })
        .catch(() => null);
      if (lyricsTrackPath !== path) return;
    }
    lyricLines = res ? toLyricLines(res) : [];
    lyricsLoaded = true;
  }

  $effect(() => {
    const next = track;
    void loadMiniLyrics(next);
  });

  let seekGuard: { target: number; until: number } | null = null;

  const { stopRingAnim, startEndAnim, commitSeek, onSeekKeyDown, onRimDown, endSeekDrag } =
    createSeekController({
      getDuration: () => duration,
      getTime: () => time,
      setTime: (v) => (time = v),
      getMenuOpen: () => menuOpen,
      getSmoothTime: () => smoothTime,
      setSmoothTime: (v) => (smoothTime = v),
      setPreviewTime: (v) => (previewTime = v),
      getPreviewTime: () => previewTime,
      setSeeking: (v) => (seeking = v),
      getSeeking: () => seeking,
      getRingAnim: () => ringAnim,
      setRingAnim: (v) => (ringAnim = v),
      getSeekGuard: () => seekGuard,
      setSeekGuard: (v) => (seekGuard = v),
      anchorSmooth,
      sendSeek: (value) => sendMiniCommand({ type: "seek", value }),
    });

  function loop(): void {
    if (playing && !seeking && smoothAt) {
      const live = smoothAnchor + ((performance.now() - smoothAt) / 1000) * smoothRate;
      smoothTime = duration > 0 ? Math.min(duration, live) : live;
    }
    raf = requestAnimationFrame(loop);
  }

  $effect(() => {
    raf = requestAnimationFrame(loop);
    return () => {
      cancelAnimationFrame(raf);
      raf = 0;
    };
  });

  const displayTime = $derived(seeking ? previewTime : smoothTime);
  const seekRatio = $derived(duration > 0 ? Math.min(1, displayTime / duration) : 0);
  const volPct = $derived(Math.round(volume * 100));
  const lyricsSynced = $derived(lyricLines.some((l) => l.time >= 0));
  const activeLyric = $derived.by(() => {
    if (!lyricsOpen || lyricLines.length === 0) return "";
    if (!lyricsSynced) {
      const line = lyricLines.find((l) => l.text.trim() && !isInstrumental(l.text));
      return line?.text ?? "";
    }
    const idx = activeLyricIndex(lyricLines, smoothTime);
    if (idx < 0) return "";
    const line = lyricLines[idx];
    return isInstrumental(line.text) ? "♪" : line.text;
  });

  let volTimer: ReturnType<typeof setTimeout> | undefined;
  function clearVolTimer(): void {
    if (volTimer) clearTimeout(volTimer);
    volTimer = undefined;
  }
  function armVolTimer(): void {
    clearVolTimer();
    volTimer = setTimeout(() => {
      showVol = false;
      volTimer = undefined;
    }, VOL_IDLE_MS);
  }
  function showVolume(): void {
    showVol = true;
    armVolTimer();
  }
  function hideVolume(): void {
    showVol = false;
    clearVolTimer();
  }
  function closeMenu(): void {
    menuOpen = false;
  }
  function toggleMenu(): void {
    hideVolume();
    menuOpen = !menuOpen;
  }

  function expand(): void {
    closeMenu();
    sendMiniCommand({ type: "expand" });
    sendMiniClosed();
    void win.hide();
  }

  function onKey(e: KeyboardEvent): void {
    if (e.repeat) return;
    if (e.code === "Space") {
      e.preventDefault();
      sendMiniCommand({ type: "toggle" });
    } else if (e.code === "Escape") {
      if (showVol) hideVolume();
      else if (menuOpen) closeMenu();
      else expand();
    } else if (e.code === "ArrowUp" || e.code === "ArrowDown") {
      e.preventDefault();
      setVolume(volume + (e.code === "ArrowUp" ? 0.05 : -0.05));
      showVolume();
    } else if (duration > 0 && e.code === "ArrowRight") {
      e.preventDefault();
      commitSeek(time + 5);
    } else if (duration > 0 && e.code === "ArrowLeft") {
      e.preventDefault();
      commitSeek(time - 5);
    }
  }

  onMount(() =>
    mountMiniPlayer({
      getTrack: () => track,
      setTrack: (v) => (track = v),
      getTime: () => time,
      setTime: (v) => (time = v),
      getSmoothTime: () => smoothTime,
      setSmoothTime: (v) => (smoothTime = v),
      getDuration: () => duration,
      setDuration: (v) => (duration = v),
      setPlaying: (v) => (playing = v),
      setShuffle: (v) => (shuffle = v),
      setLoopMode: (v) => (loopMode = v),
      setLyricsOpen: (v) => (lyricsOpen = v),
      setVolume: (v) => (volume = v),
      setMuted: (v) => (muted = v),
      closeMenu,
      hideVolume,
      anchorSmooth,
      stopRingAnim,
      startEndAnim,
      getSeekGuard: () => seekGuard,
      setSeekGuard: (v) => (seekGuard = v),
      getRingAnim: () => ringAnim,
      getSmoothAnchor: () => smoothAnchor,
      getSmoothAt: () => smoothAt,
      getSmoothRate: () => smoothRate,
      setSmoothAnchor: (v) => (smoothAnchor = v),
      setSmoothAt: (v) => (smoothAt = v),
      setSmoothRate: (v) => (smoothRate = v),
      syncVolumeFromStorage,
      syncAccentFromStorage,
      syncThemeFromStorage,
      onKey,
      onSeekEnd: endSeekDrag,
      clearVolTimer,
    }),
  );
</script>

<svelte:head>
  <style>
    html,
    body {
      background: transparent !important;
    }
  </style>
</svelte:head>

<div class="mini" class:menu-open={menuOpen} class:seeking onwheel={onWheel}>
  <MiniPlayerDisplay
    {track}
    {menuOpen}
    {lyricsOpen}
    {activeLyric}
    {lyricsLoaded}
    hasLyricLines={lyricLines.length > 0}
    {displayTime}
    {duration}
  />

  <MiniPlayerSeekRing
    {seekRatio}
    {displayTime}
    {duration}
    {menuOpen}
    {seeking}
    {onRimDown}
    onLostPointerCapture={endSeekDrag}
    {onSeekKeyDown}
  />

  <MiniPlayerActions
    {menuOpen}
    hasTrack={!!track}
    {playing}
    {shuffle}
    {loopMode}
    {lyricsOpen}
    {muted}
    {volume}
    {showVol}
    {volPct}
    onToggleMenu={toggleMenu}
    onTogglePlay={() => sendMiniCommand({ type: "toggle" })}
    onNext={() => sendMiniCommand({ type: "next" })}
    onPrev={() => sendMiniCommand({ type: "prev" })}
    onToggleLoop={() => sendMiniCommand({ type: "toggleLoop" })}
    onToggleShuffle={() => sendMiniCommand({ type: "toggleShuffle" })}
    onToggleLyrics={() => sendMiniCommand({ type: "toggleLyrics" })}
    onExpand={expand}
    onVolumePress={() => (showVol ? hideVolume() : showVolume())}
    onVolumeDblClick={(e) => {
      e.preventDefault();
      toggleMute();
      showVolume();
    }}
  />
</div>

<style>
  .mini {
    position: relative;
    width: 100%;
    height: 100%;
    background: transparent;
    color: #f2eee6;
    overflow: hidden;
    isolation: isolate;
    user-select: none;
  }
</style>
