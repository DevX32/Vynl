<script lang="ts">
  import { onMount } from "svelte";
  import { fade, scale } from "svelte/transition";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import {
    currentMonitor,
    getCurrentWindow,
    PhysicalPosition,
    PhysicalSize,
  } from "@tauri-apps/api/window";
  import {
    Expand,
    MicVocal,
    Pause,
    Play,
    Repeat,
    Repeat1,
    Shuffle,
    SkipBack,
    SkipForward,
    Volume2,
    VolumeOff,
  } from "lucide-svelte";
  import { getLibrary, refreshLibrary } from "@state/library.svelte";
  import { vynl } from "@lib/api/vynl";
  import { applyAccentColor } from "@lib/util/color";
  import { applyTheme, THEME_STORAGE_KEY } from "@lib/app/theme";
  import {
    MINI_STATE_EVENT,
    requestMiniState,
    sendMiniCommand,
    sendMiniClosed,
  } from "@lib/app/mini-sync";
  import { blobSrc, fmtTime } from "../../lib/util/format";
  import { t } from "@lib/i18n";
  import { isInstrumental, toLyricLines } from "@lib/lyrics/parse";
  import type { LyricLine } from "@lib/lyrics/parse";
  import type { MiniSyncState } from "@lib/api/types";

  const win = getCurrentWindow();

  const WINDOW_SIZE = 280;
  const RIM_R = 96;
  const RIM_MID = 120;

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

  const RESYNC_SECS = 2;
  let smoothAnchor = 0;
  let smoothAt = 0;
  let smoothRate = 1;

  function anchorSmooth(value: number, now = performance.now()): void {
    smoothAnchor = value;
    smoothAt = now;
    smoothRate = 1;
    smoothTime = value;
  }

  const VOLUME_KEY = "vynl.volume";
  const MUTED_KEY = "vynl.muted";

  function loadVolume(): number {
    if (typeof localStorage === "undefined") return 0.3;
    const raw = Number(localStorage.getItem(VOLUME_KEY) ?? "0.3");
    return Number.isFinite(raw) ? Math.min(1, Math.max(0, raw)) : 0.3;
  }

  function loadMuted(): boolean {
    if (typeof localStorage === "undefined") return false;
    return localStorage.getItem(MUTED_KEY) === "1";
  }

  let volume = $state(loadVolume());
  let muted = $state(loadMuted());

  function syncVolumeFromStorage(): void {
    volume = loadVolume();
    muted = loadMuted();
  }

  const ACCENT_KEY = "vynl.accent";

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

  function clampRatio(ratio: number): number {
    return Math.min(1, Math.max(0, ratio));
  }

  function activeLyricIndex(list: LyricLine[], t: number): number {
    let lo = 0;
    let hi = list.length - 1;
    let idx = -1;
    while (lo <= hi) {
      const mid = (lo + hi) >> 1;
      const time = list[mid].time;
      if (time >= 0 && time <= t) {
        idx = mid;
        lo = mid + 1;
      } else if (time > t) hi = mid - 1;
      else lo = mid + 1;
    }
    if (idx >= 0 && idx === list.length - 1 && t - list[idx].time > 10) return -1;
    return idx;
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

  function previewSeekAt(ratio: number): void {
    if (duration <= 0) return;
    previewTime = clampRatio(ratio) * duration;
  }

  let seekGuard: { target: number; until: number } | null = null;

  function stopRingAnim(): void {
    if (ringAnim) cancelAnimationFrame(ringAnim);
    ringAnim = 0;
  }

  function commitSeek(value: number): void {
    if (!Number.isFinite(value)) return;
    stopRingAnim();
    const next = Math.min(duration, Math.max(0, value));
    const now = performance.now();
    time = next;
    seekGuard = { target: next, until: now + 1500 };
    anchorSmooth(next, now);
    sendMiniCommand({ type: "seek", value: next });
  }

  function onSeekKeyDown(e: KeyboardEvent): void {
    if (duration <= 0 || menuOpen) return;
    let next = time;
    if (e.key === "ArrowRight") next += 5;
    else if (e.key === "ArrowLeft") next -= 5;
    else if (e.key === "PageUp") next += 15;
    else if (e.key === "PageDown") next -= 15;
    else if (e.key === "Home") next = 0;
    else if (e.key === "End") next = duration;
    else return;
    e.preventDefault();
    e.stopPropagation();
    commitSeek(next);
  }

  function rimRatio(e: PointerEvent, el: SVGGraphicsElement): number {
    const r = el.getBoundingClientRect();
    const dx = e.clientX - (r.left + r.width / 2);
    const dy = e.clientY - (r.top + r.height / 2);
    return (((Math.atan2(dy, dx) * 180) / Math.PI + 90 + 360) % 360) / 360;
  }

  let seekEnd: (() => void) | null = null;

  function beginSeek(e: PointerEvent, el: SVGGraphicsElement): void {
    if (duration <= 0 || menuOpen) return;
    seeking = true;
    try {
      el.setPointerCapture(e.pointerId);
    } catch {}
    let angle = clampRatio(rimRatio(e, el)) * 360;
    let lastRaw = angle;
    previewSeekAt(angle / 360);
    const move = (ev: PointerEvent): void => {
      const raw = rimRatio(ev, el) * 360;
      let delta = raw - lastRaw;
      if (delta > 180) delta -= 360;
      if (delta < -180) delta += 360;
      lastRaw = raw;
      angle = Math.min(360, Math.max(0, angle + delta));
      previewSeekAt(angle / 360);
    };
    const cancelDrag = (): void => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", up);
      seeking = false;
      seekEnd = null;
      anchorSmooth(time);
    };
    const up = (): void => {
      const value = previewTime;
      cancelDrag();
      commitSeek(value);
    };
    seekEnd = cancelDrag;
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", up);
  }

  function onRimDown(e: PointerEvent): void {
    beginSeek(e, e.currentTarget as SVGGraphicsElement);
  }

  function endSeekDrag(): void {
    if (!seeking) return;
    seekEnd?.();
  }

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

  const seekRad = $derived(((seekRatio * 360 - 90) * Math.PI) / 180);
  const headX = $derived(RIM_MID + RIM_R * Math.cos(seekRad));
  const headY = $derived(RIM_MID + RIM_R * Math.sin(seekRad));

  function arcPath(ratio: number): string {
    const sweep = Math.min(0.9999, Math.max(0, ratio)) * Math.PI * 2;
    const x = RIM_MID + RIM_R * Math.sin(sweep);
    const y = RIM_MID - RIM_R * Math.cos(sweep);
    const large = sweep > Math.PI ? 1 : 0;
    return `M ${RIM_MID} ${RIM_MID - RIM_R} A ${RIM_R} ${RIM_R} 0 ${large} 1 ${x} ${y}`;
  }

  const RING_R = 84;
  const RING_STEP = 360 / 8;

  function slot(i: number): string {
    const rad = ((i * RING_STEP - 90) * Math.PI) / 180;
    const x = Math.round(Math.cos(rad) * RING_R);
    const y = Math.round(Math.sin(rad) * RING_R);
    return `--x:${x}px;--y:${y}px;--i:${i};`;
  }

  const VOL_IDLE_MS = 2500;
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

  async function anchorInitial(): Promise<void> {
    try {
      const scale = await win.scaleFactor();
      const mon = await currentMonitor();
      if (!mon) return;
      const size = Math.round(WINDOW_SIZE * scale);
      await win.setSize(new PhysicalSize(size, size));
      const wa = mon.workArea;
      await win.setPosition(
        new PhysicalPosition(
          wa.position.x + Math.round(16 * scale),
          wa.position.y + wa.size.height - size - Math.round(16 * scale),
        ),
      );
    } catch (e) {
      console.warn("mini dock anchor failed:", e);
    }
  }

  function expand(): void {
    closeMenu();
    sendMiniCommand({ type: "expand" });
    sendMiniClosed();
    void win.hide();
  }

  onMount(() => {
    void (async () => {
      try {
        const settings = await vynl.getSettings();
        applyTheme(settings.theme, false);
        applyAccentColor(settings.accentColor, false);
        syncAccentFromStorage();
      } catch {}
    })();
    requestMiniState();
    void anchorInitial();

    const offTick = vynl.onPlaybackTick((tick) => {
      const now = performance.now();
      let position = tick.position;
      if (seekGuard) {
        const stale =
          Math.abs(position - seekGuard.target) > 1.5 && performance.now() < seekGuard.until;
        if (stale) position = time;
        else seekGuard = null;
      }
      if (tick.duration && tick.duration > 0) duration = tick.duration;
      const endedByReset =
        !tick.finished &&
        !tick.playing &&
        !seekGuard &&
        duration > 0 &&
        smoothTime > duration - 2 &&
        tick.position < 0.5;
      if (tick.finished || endedByReset) {
        playing = false;
        smoothAt = 0;
        time = duration;
        stopRingAnim();
        const from = smoothTime;
        const start = performance.now();
        const toFull = Math.max(0, duration - from) > 0.5 ? 180 : 0;
        const total = toFull + 500;
        const step = (now: number): void => {
          const elapsed = now - start;
          if (toFull > 0 && elapsed < toFull) {
            smoothTime = from + (duration - from) * (elapsed / toFull);
          } else {
            const p = Math.min(1, (elapsed - toFull) / 500);
            const ease = 1 - Math.pow(1 - p, 3);
            smoothTime = duration * (1 - ease);
          }
          if (elapsed < total) ringAnim = requestAnimationFrame(step);
          else {
            smoothTime = 0;
            ringAnim = 0;
          }
        };
        ringAnim = requestAnimationFrame(step);
        return;
      }
      if (tick.playing) stopRingAnim();
      if (ringAnim) return;
      time = position;
      playing = tick.playing && !tick.finished;
      if (!playing) {
        anchorSmooth(position, now);
      } else if (!seekGuard) {
        if (!smoothAt) {
          anchorSmooth(position, now);
        } else {
          const elapsed = (now - smoothAt) / 1000;
          const shown = smoothAnchor + elapsed * smoothRate;
          const error = position - shown;
          if (Math.abs(error) > RESYNC_SECS) {
            anchorSmooth(position, now);
          } else {
            smoothAnchor = shown;
            smoothAt = now;
            smoothTime = shown;
            smoothRate = Math.min(1.06, Math.max(0.94, 1 + error / 4));
          }
        }
      }
    });

    let disposed = false;
    let offSync: UnlistenFn | null = null;
    let offClose: UnlistenFn | null = null;
    void listen<MiniSyncState>(MINI_STATE_EVENT, (e) => {
      const nextState = e.payload;
      if (!nextState) return;
      const changed = nextState.track?.id !== track?.id;
      track = nextState.track;
      playing = nextState.playing;
      if (!playing) anchorSmooth(time);
      shuffle = nextState.shuffle ?? false;
      loopMode = nextState.loop ?? "off";
      lyricsOpen = nextState.lyricsOpen ?? false;
      if (typeof nextState.volume === "number") {
        volume = Math.min(1, Math.max(0, nextState.volume));
      }
      if (typeof nextState.muted === "boolean") {
        muted = nextState.muted;
      }
      if (nextState.track) {
        duration = nextState.track.duration;
        if (changed) {
          stopRingAnim();
          time = 0;
          anchorSmooth(0);
        }
      } else {
        stopRingAnim();
        duration = 0;
        time = 0;
        anchorSmooth(0);
      }
    }).then((fn) => {
      if (disposed) fn();
      else offSync = fn;
    });

    void win
      .onCloseRequested((event) => {
        event.preventDefault();
        closeMenu();
        sendMiniClosed();
        void win.hide();
      })
      .then((fn) => {
        if (disposed) fn();
        else offClose = fn;
      });

    const onStorage = (): void => {
      syncVolumeFromStorage();
      syncAccentFromStorage();
      syncThemeFromStorage();
    };
    window.addEventListener("storage", onStorage);
    const onBlur = (): void => {
      closeMenu();
      hideVolume();
    };
    window.addEventListener("blur", onBlur);

    const onKey = (e: KeyboardEvent): void => {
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
    };
    window.addEventListener("keydown", onKey);

    void (async () => {
      try {
        await refreshLibrary();
        const saved = await vynl.loadNowPlaying();
        if (!saved) return;
        const tracks = getLibrary();
        const hit =
          tracks.find((item) => item.id === saved.id) ??
          tracks.find((item) => item.path === saved.path);
        if (hit) {
          track = {
            id: hit.id,
            path: hit.path,
            title: hit.title,
            artist: hit.artist,
            album: hit.album,
            cover: hit.cover,
            duration: hit.duration,
          };
          if (hit.duration > 0) duration = hit.duration;
        }
        const savedTime = saved.time ?? 0;
        time = savedTime;
        anchorSmooth(savedTime);
      } catch (e) {
        console.warn("mini restore failed:", e);
      }
    })();

    return () => {
      disposed = true;
      seekEnd?.();
      offTick();
      offSync?.();
      offClose?.();
      clearVolTimer();
      stopRingAnim();
      window.removeEventListener("storage", onStorage);
      window.removeEventListener("blur", onBlur);
      window.removeEventListener("keydown", onKey);
    };
  });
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
  <div class="disc" data-tauri-drag-region="deep" aria-hidden="true">
    {#if track?.cover}
      <img class="label" use:blobSrc={track.cover} alt="" draggable="false" />
    {:else}
      <div class="label placeholder">
        <span class="ph">
          <span class="ph-mark display">VYNL</span>
        </span>
      </div>
    {/if}
  </div>

  <div class="sheen" aria-hidden="true"></div>
  <div class="menu-scrim" class:show={menuOpen || (lyricsOpen && !!track)} aria-hidden="true"></div>

  <svg class="rim" viewBox="0 0 240 240" shape-rendering="geometricPrecision">
    <circle class="rim-track" cx={RIM_MID} cy={RIM_MID} r={RIM_R} />
    {#if seekRatio > 0}
      <path class="rim-fill" d={arcPath(seekRatio)} />
    {/if}
    {#if duration > 0}
      <g class="rim-head" aria-hidden="true" transform={`translate(${headX} ${headY})`}>
        <rect class="rim-glow" x="-6" y="-6" width="12" height="12" rx="4" transform="rotate(45)" />
        <rect
          class="rim-diamond"
          x="-3.5"
          y="-3.5"
          width="7"
          height="7"
          rx="2"
          transform="rotate(45)"
        />
      </g>
    {/if}
    <circle
      class="rim-hit"
      cx={RIM_MID}
      cy={RIM_MID}
      r={RIM_R}
      role="slider"
      aria-label={t("player.seek")}
      aria-valuemin={0}
      aria-valuemax={duration}
      aria-valuenow={duration > 0 ? Math.round(displayTime) : 0}
      aria-disabled={duration <= 0 || menuOpen}
      tabindex={duration > 0 && !menuOpen ? 0 : -1}
      onpointerdown={onRimDown}
      onlostpointercapture={endSeekDrag}
      onkeydown={onSeekKeyDown}
    />
  </svg>

  {#if track}
    <div class="time mono" aria-hidden="true">
      <span>{fmtTime(displayTime)}</span>
      <span class="time-sep">/</span>
      <span class="time-total">{fmtTime(duration)}</span>
    </div>
  {/if}

  {#if lyricsOpen && !menuOpen && track && (activeLyric || (lyricsLoaded && lyricLines.length === 0))}
    <div class="mini-lyric" aria-hidden="true">
      {#key activeLyric || "no-lyrics"}
        <span class="mini-lyric-text" in:fade={{ duration: 220 }} out:fade={{ duration: 140 }}>
          {activeLyric || t("lyrics.noLyricsFound")}
        </span>
      {/key}
    </div>
  {/if}

  <button
    class="trigger"
    class:open={menuOpen}
    onclick={toggleMenu}
    aria-label={t("player.miniPlayer")}
    aria-expanded={menuOpen}
  ></button>

  <div class="radial" class:open={menuOpen}>
    <button
      class="radial-btn main"
      style={slot(0)}
      onclick={() => sendMiniCommand({ type: "toggle" })}
      aria-label={playing ? t("common.pause") : t("common.play")}
      disabled={!track}
    >
      {#if playing}
        <Pause size={15} fill="currentColor" stroke-width={0} />
      {:else}
        <Play size={15} fill="currentColor" stroke-width={0} />
      {/if}
    </button>
    <button
      class="radial-btn"
      style={slot(1)}
      onclick={() => sendMiniCommand({ type: "next" })}
      aria-label={t("player.next")}
      disabled={!track}
    >
      <SkipForward size={15} fill="currentColor" stroke-width={0} />
    </button>
    <button
      class="radial-btn"
      class:on={loopMode !== "off"}
      style={slot(2)}
      onclick={() => sendMiniCommand({ type: "toggleLoop" })}
      aria-label={loopMode === "one"
        ? t("player.repeatOne")
        : loopMode === "all"
          ? t("player.repeatAll")
          : t("player.repeatOff")}
      aria-pressed={loopMode !== "off"}
    >
      {#if loopMode === "one"}
        <Repeat1 size={15} stroke-width={1.6} />
      {:else}
        <Repeat size={15} stroke-width={1.6} />
      {/if}
    </button>
    <button
      class="radial-btn"
      style={slot(3)}
      onclick={() => (showVol ? hideVolume() : showVolume())}
      ondblclick={(e) => {
        e.preventDefault();
        toggleMute();
        showVolume();
      }}
      aria-label={muted ? t("player.unmute") : t("player.mute")}
    >
      {#if muted || volume === 0}
        <VolumeOff size={15} stroke-width={1.6} />
      {:else}
        <Volume2 size={15} stroke-width={1.6} />
      {/if}
    </button>
    <button
      class="radial-btn"
      style={slot(4)}
      onclick={expand}
      aria-label={t("player.expandPlayer")}
    >
      <Expand size={15} stroke-width={1.6} />
    </button>
    <button
      class="radial-btn"
      class:on={shuffle}
      style={slot(5)}
      onclick={() => sendMiniCommand({ type: "toggleShuffle" })}
      aria-label={t("common.shuffle")}
      aria-pressed={shuffle}
    >
      <Shuffle size={15} stroke-width={1.6} />
    </button>
    <button
      class="radial-btn"
      style={slot(7)}
      onclick={() => sendMiniCommand({ type: "prev" })}
      aria-label={t("player.previous")}
      disabled={!track}
    >
      <SkipBack size={15} fill="currentColor" stroke-width={0} />
    </button>
    <button
      class="radial-btn"
      class:on={lyricsOpen}
      style={slot(6)}
      onclick={() => sendMiniCommand({ type: "toggleLyrics" })}
      aria-label={t("player.lyrics")}
      aria-pressed={lyricsOpen}
      disabled={!track}
    >
      <MicVocal size={15} stroke-width={1.6} />
    </button>
  </div>

  {#if showVol}
    <div class="vol-hud" in:scale={{ duration: 140, start: 0.92 }} out:fade={{ duration: 100 }}>
      <span class="vol-hint">{t("player.scrollVolume")}</span>
      <span class="vol-track" aria-hidden="true">
        <span class="vol-fill" style:width={`${volPct}%`}></span>
      </span>
    </div>
  {/if}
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

  .disc {
    position: absolute;
    inset: 15px;
    border-radius: 50%;
    background:
      radial-gradient(circle at 34% 22%, rgba(255, 255, 255, 0.07), transparent 42%),
      repeating-radial-gradient(circle at 50% 50%, #101014 0 1px, #17171c 1px 3px, #0d0d11 3px 5px),
      #0c0c0f;
    box-shadow:
      inset 0 0 0 1px rgba(255, 255, 255, 0.07),
      inset 0 0 0 6px rgba(0, 0, 0, 0.55),
      inset 0 0 46px rgba(0, 0, 0, 0.7);
  }

  .label {
    position: absolute;
    left: 50%;
    top: 50%;
    width: 106px;
    height: 106px;
    transform: translate(-50%, -50%);
    border-radius: 50%;
    object-fit: cover;
    background: #191920;
    box-shadow:
      0 0 0 1px rgba(255, 255, 255, 0.08),
      0 1px 8px rgba(0, 0, 0, 0.4);
  }

  .label.placeholder {
    display: flex;
    align-items: center;
    justify-content: center;
    background:
      radial-gradient(circle at 50% 40%, rgba(255, 255, 255, 0.08), transparent 65%), #141419;
    color: rgba(242, 238, 230, 0.5);
  }

  .ph {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 5px;
  }

  .ph-mark {
    font-size: 7px;
    letter-spacing: 0.32em;
    text-indent: 0.32em;
  }

  .sheen {
    position: absolute;
    inset: 15px;
    z-index: 3;
    border-radius: 50%;
    background: conic-gradient(
      from 210deg at 50% 50%,
      transparent 0deg,
      rgba(255, 255, 255, 0.05) 18deg,
      transparent 46deg,
      transparent 188deg,
      rgba(255, 255, 255, 0.035) 212deg,
      transparent 238deg
    );
    mix-blend-mode: screen;
    pointer-events: none;
  }

  .rim {
    position: absolute;
    inset: 0;
    z-index: 6;
    width: 100%;
    height: 100%;
    pointer-events: none;
    transition: opacity 0.18s ease;
  }

  .mini.menu-open .rim {
    opacity: 0.25;
  }

  .mini.menu-open .rim-hit {
    pointer-events: none;
  }

  .rim-track {
    fill: none;
    stroke: var(--line-strong);
    stroke-width: 2.5;
  }

  .rim-fill {
    fill: none;
    stroke: var(--accent);
    stroke-width: 2.5;
    stroke-linecap: round;
  }

  .rim-head {
    opacity: 0;
    transition: opacity 0.18s ease;
  }

  .mini:hover .rim-head,
  .mini.seeking .rim-head {
    opacity: 1;
  }

  .mini.menu-open .rim-head {
    opacity: 0;
  }

  .rim-glow {
    fill: var(--accent);
    opacity: 0.2;
  }

  .rim-diamond {
    fill: var(--accent);
  }

  .rim-hit {
    fill: none;
    stroke: transparent;
    stroke-width: 24;
    pointer-events: stroke;
    cursor: grab;
    outline: none;
  }

  .rim-hit:active {
    cursor: grabbing;
  }

  .time {
    position: absolute;
    left: 50%;
    bottom: 48px;
    z-index: 12;
    display: flex;
    align-items: center;
    gap: 7px;
    transform: translateX(-50%);
    padding: 3px 9px;
    border-radius: var(--radius-sm);
    background: color-mix(in srgb, var(--bg) 78%, transparent);
    border: 1px solid color-mix(in srgb, var(--line-strong) 80%, transparent);
    box-shadow: 0 1px 6px rgba(0, 0, 0, 0.35);
    color: var(--text);
    font-size: 10px;
    line-height: 1;
    letter-spacing: 0.04em;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
    pointer-events: none;
    opacity: 0;
    visibility: hidden;
    transition:
      opacity 0.18s ease,
      visibility 0.18s;
  }

  .mini:hover .time {
    opacity: 1;
    visibility: visible;
  }

  .mini.menu-open .time {
    opacity: 0;
    visibility: hidden;
  }

  .time-sep {
    color: var(--faint);
  }

  .time-total {
    color: var(--faint);
  }

  .mini-lyric {
    position: absolute;
    left: 50%;
    top: 50%;
    z-index: 12;
    display: grid;
    place-items: center;
    width: min(154px, calc(100% - 40px));
    transform: translate(-50%, -50%);
    padding: 0;
    pointer-events: none;
    text-align: center;
  }

  .mini-lyric-text {
    grid-area: 1 / 1;
    color: var(--text);
    font-size: 14px;
    line-height: 1.45;
    letter-spacing: 0.01em;
    white-space: pre-line;
    overflow-wrap: anywhere;
    text-shadow: 0 1px 8px rgba(0, 0, 0, 0.7);
  }

  .trigger {
    position: absolute;
    left: 50%;
    top: 50%;
    z-index: 10;
    width: 108px;
    height: 108px;
    transform: translate(-50%, -50%);
    border: none;
    border-radius: 50%;
    background: transparent;
    cursor: pointer;
    outline: none;
    transition: box-shadow 0.15s;
  }

  .trigger.open {
    box-shadow:
      0 0 0 1px var(--hover-border),
      0 0 24px var(--accent-soft);
  }

  .trigger:focus-visible {
    outline: none;
    box-shadow: none;
  }

  .radial {
    position: absolute;
    inset: 0;
    z-index: 14;
    pointer-events: none;
  }

  .radial-btn {
    position: absolute;
    left: calc(50% + var(--x));
    top: calc(50% + var(--y));
    width: 35px;
    height: 35px;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0;
    border-radius: var(--radius-md);
    border: 1px solid var(--line-strong);
    background: var(--bg-raise);
    color: var(--faint);
    cursor: pointer;
    opacity: 0;
    visibility: hidden;
    pointer-events: none;
    transform: translate(-50%, -50%) rotate(45deg) scale(0.35);
    transition:
      opacity 0.16s ease,
      transform 0.22s cubic-bezier(0.2, 0.9, 0.3, 1.15),
      visibility 0.22s,
      background 0.12s,
      border-color 0.12s,
      color 0.12s;
  }

  .radial-btn :global(svg) {
    transform: rotate(-45deg);
  }

  .radial.open .radial-btn {
    opacity: 1;
    visibility: visible;
    pointer-events: auto;
    transform: translate(-50%, -50%) rotate(45deg) scale(1);
    transition-delay: calc(var(--i) * 16ms);
  }

  .radial-btn:hover:not(:disabled) {
    color: var(--text);
    background: var(--hover-surface);
    border-color: var(--hover-border);
    box-shadow: var(--shadow-sm);
  }

  .radial.open .radial-btn:active:not(:disabled) {
    transform: translate(-50%, -50%) rotate(45deg) scale(0.9);
  }

  .radial-btn:focus-visible {
    box-shadow: 0 0 0 2px var(--accent);
  }

  .radial-btn:disabled,
  .radial.open .radial-btn:disabled {
    opacity: 0.4;
    cursor: default;
  }

  .radial-btn.main {
    border-color: transparent;
    background: color-mix(in srgb, var(--accent) 88%, var(--bg));
    color: var(--accent-text);
  }

  .radial-btn.main:hover:not(:disabled) {
    color: var(--accent-text);
    background: color-mix(in srgb, var(--accent) 82%, var(--text));
    border-color: transparent;
    box-shadow: 0 0 0 4px color-mix(in srgb, var(--accent) 22%, transparent);
  }

  .radial-btn.on {
    color: var(--accent);
    background: var(--accent-soft);
    border-color: color-mix(in srgb, var(--accent) 55%, transparent);
  }

  .menu-scrim {
    position: absolute;
    inset: 15px;
    z-index: 5;
    border-radius: 50%;
    background: var(--overlay-bg);
    backdrop-filter: blur(var(--overlay-blur));
    opacity: 0;
    visibility: hidden;
    pointer-events: none;
    transition:
      opacity 0.18s ease,
      visibility 0.18s;
  }

  .menu-scrim.show {
    opacity: 1;
    visibility: visible;
  }

  .vol-hud {
    position: absolute;
    left: 50%;
    top: 50%;
    z-index: 18;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    padding: 5px 8px 6px;
    border-radius: var(--radius-sm);
    background: color-mix(in srgb, var(--bg-raise) 92%, transparent);
    border: 1px solid var(--line-strong);
    box-shadow: var(--shadow-sm);
    color: var(--text);
    transform: translate(-50%, -50%);
    pointer-events: none;
  }

  .vol-track {
    display: block;
    width: 64px;
    height: 3px;
    border-radius: var(--radius-sm);
    background: var(--line-strong);
    overflow: hidden;
  }

  .vol-fill {
    display: block;
    height: 100%;
    border-radius: inherit;
    background: var(--accent);
    transition: width 0.12s ease;
  }

  .vol-hint {
    font-size: 8px;
    line-height: 1;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--faint);
  }
</style>
