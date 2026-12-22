<script lang="ts">
  import { fade, scale } from "svelte/transition";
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
  import { t } from "@lib/i18n";
  import { slot } from "./mini-player-logic";

  type Props = {
    menuOpen: boolean;
    hasTrack: boolean;
    playing: boolean;
    shuffle: boolean;
    loopMode: "off" | "all" | "one";
    lyricsOpen: boolean;
    muted: boolean;
    volume: number;
    showVol: boolean;
    volPct: number;
    onToggleMenu: () => void;
    onTogglePlay: () => void;
    onNext: () => void;
    onPrev: () => void;
    onToggleLoop: () => void;
    onToggleShuffle: () => void;
    onToggleLyrics: () => void;
    onExpand: () => void;
    onVolumePress: () => void;
    onVolumeDblClick: (e: MouseEvent) => void;
  };

  let {
    menuOpen,
    hasTrack,
    playing,
    shuffle,
    loopMode,
    lyricsOpen,
    muted,
    volume,
    showVol,
    volPct,
    onToggleMenu,
    onTogglePlay,
    onNext,
    onPrev,
    onToggleLoop,
    onToggleShuffle,
    onToggleLyrics,
    onExpand,
    onVolumePress,
    onVolumeDblClick,
  }: Props = $props();
</script>

<button
  class="trigger"
  class:open={menuOpen}
  onclick={onToggleMenu}
  aria-label={t("player.miniPlayer")}
  aria-expanded={menuOpen}
></button>

<div class="radial" class:open={menuOpen}>
  <button
    class="radial-btn main"
    style={slot(0)}
    onclick={onTogglePlay}
    aria-label={playing ? t("common.pause") : t("common.play")}
    disabled={!hasTrack}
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
    onclick={onNext}
    aria-label={t("player.next")}
    disabled={!hasTrack}
  >
    <SkipForward size={15} fill="currentColor" stroke-width={0} />
  </button>
  <button
    class="radial-btn"
    class:on={loopMode !== "off"}
    style={slot(2)}
    onclick={onToggleLoop}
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
    onclick={onVolumePress}
    ondblclick={onVolumeDblClick}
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
    onclick={onExpand}
    aria-label={t("player.expandPlayer")}
  >
    <Expand size={15} stroke-width={1.6} />
  </button>
  <button
    class="radial-btn"
    class:on={shuffle}
    style={slot(5)}
    onclick={onToggleShuffle}
    aria-label={t("common.shuffle")}
    aria-pressed={shuffle}
  >
    <Shuffle size={15} stroke-width={1.6} />
  </button>
  <button
    class="radial-btn"
    style={slot(7)}
    onclick={onPrev}
    aria-label={t("player.previous")}
    disabled={!hasTrack}
  >
    <SkipBack size={15} fill="currentColor" stroke-width={0} />
  </button>
  <button
    class="radial-btn"
    class:on={lyricsOpen}
    style={slot(6)}
    onclick={onToggleLyrics}
    aria-label={t("player.lyrics")}
    aria-pressed={lyricsOpen}
    disabled={!hasTrack}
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

<style>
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
