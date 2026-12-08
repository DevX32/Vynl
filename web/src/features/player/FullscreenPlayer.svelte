<script lang="ts">
  import { onMount } from "svelte";
  import { fade } from "svelte/transition";
  import { Volume2, VolumeOff, X } from "lucide-svelte";
  import { getCurrentTrack, getIsTrackPlaying, getCurrentTime } from "@state/now-playing.svelte";
  import {
    getCurrentMuted,
    getCurrentVolume,
    toggleMute,
    getLyricsOpen,
    toggleLyrics,
    closeLyrics,
  } from "@state/player.svelte";
  import { fmtTime } from "../../lib/util/format";
  import { t } from "@lib/i18n";
  import NowPlayingArt from "./NowPlayingArt.svelte";
  import LyricsOverlay from "./LyricsOverlay.svelte";
  import ArtBackdrop from "../../components/ArtBackdrop.svelte";
  import SeekSlider from "./SeekSlider.svelte";
  import TransportControls from "./TransportControls.svelte";
  import VolumeSlider from "./VolumeSlider.svelte";
  import DiamondButton from "../../components/DiamondButton.svelte";

  let { onclose }: { onclose: () => void } = $props();

  const track = $derived(getCurrentTrack());
  const seekDur = $derived(track?.duration ?? 0);
  const lyricsOpen = $derived(getLyricsOpen());

  function close(): void {
    if (lyricsOpen) closeLyrics();
    else onclose();
  }

  onMount(() => {
    const onKey = (e: KeyboardEvent): void => {
      if (e.key !== "Escape" || e.defaultPrevented || e.repeat) return;
      e.preventDefault();
      close();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });
</script>

<div class="fs-overlay" transition:fade={{ duration: 180 }}>
  {#if track?.cover}
    <ArtBackdrop path={track.cover} showGlow={true} />
  {/if}

  <DiamondButton class="fs-close" label={t("player.closeFullscreen")} onclick={close}>
    <X size={12} stroke-width={1.6} />
  </DiamondButton>

  {#if !lyricsOpen}
    <div class="fs-art">
      <NowPlayingArt
        current={track}
        playing={getIsTrackPlaying()}
        playError={null}
        scanning={false}
        lyricsOpen={false}
        onToggleLyrics={toggleLyrics}
        showLyricsButton={true}
      />
    </div>

    <div class="fs-controls">
      <div class="fs-transport">
        <TransportControls />
      </div>

      <div class="fs-seek">
        <span class="time mono">{fmtTime(getCurrentTime())}</span>
        <SeekSlider />
        <span class="time mono">{fmtTime(seekDur)}</span>
      </div>

      <div class="fs-vol">
        <button
          class="vol-btn"
          onclick={toggleMute}
          aria-label={getCurrentMuted() ? t("player.unmute") : t("player.mute")}
        >
          {#if getCurrentMuted() || getCurrentVolume() === 0}
            <VolumeOff size={14} stroke-width={1.5} />
          {:else}
            <Volume2 size={14} stroke-width={1.5} />
          {/if}
        </button>
        <VolumeSlider />
      </div>
    </div>
  {:else}
    <div class="fs-lyrics">
      <LyricsOverlay onclose={closeLyrics} fullscreen={true} />
    </div>
  {/if}
</div>

<style>
  .fs-overlay {
    position: fixed;
    inset: 0;
    z-index: 200;
    display: grid;
    grid-template-rows: 1fr auto;
    justify-items: center;
    align-items: center;
    gap: 24px;
    padding: 48px 40px 40px;
    background: var(--bg);
    overflow: hidden;
  }

  :global(.fs-close) {
    position: fixed !important;
    right: 12px;
    top: 50%;
    z-index: 220;
    transform: translateY(-50%) rotate(45deg) !important;
    opacity: 0;
    background: var(--hover-surface) !important;
    border-color: var(--hover-border) !important;
    color: var(--text) !important;
    transition:
      opacity 0.15s ease,
      color 0.15s,
      background 0.15s,
      border-color 0.15s !important;
  }
  :global(.fs-close:hover),
  .fs-overlay:hover :global(.fs-close) {
    opacity: 1;
  }

  .fs-art {
    position: relative;
    z-index: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    min-height: 0;
  }
  .fs-art :global(.now-art) {
    width: clamp(220px, 32vh, 360px) !important;
    aspect-ratio: 1 / 1 !important;
  }
  .fs-art :global(.lyr-btn) {
    width: 28px;
    height: 28px;
    border-radius: 6px;
    background: var(--hover-surface);
    border: 1px solid var(--hover-border);
    color: var(--text);
    margin: 8px auto 16px;
    transition:
      color 0.15s,
      background 0.15s,
      border-color 0.15s;
  }

  .fs-controls {
    position: relative;
    z-index: 1;
    width: min(100%, 560px);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 28px;
    padding-bottom: 8px;
  }

  .fs-transport {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 24px;
    --tc-icon-color: var(--dim);
    --tc-disabled-opacity: 0.3;
  }

  .fs-seek {
    width: 100%;
    display: grid;
    grid-template-columns: 44px minmax(0, 1fr) 44px;
    align-items: center;
    gap: 14px;
  }
  .fs-seek .time {
    font-size: 11px;
    color: var(--faint);
    font-variant-numeric: tabular-nums;
    text-align: center;
  }

  .fs-vol {
    display: flex;
    align-items: center;
    gap: 8px;
    --vol-width: 140px;
  }
  .fs-vol .vol-btn {
    width: 24px;
    height: 24px;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0;
    background: none;
    border: none;
    color: var(--faint);
    cursor: pointer;
    transition: color 0.15s;
  }
  .fs-vol .vol-btn:hover {
    color: var(--text);
  }

  .fs-lyrics {
    position: absolute;
    inset: 0;
    z-index: 5;
  }
  .fs-lyrics :global(.lyrics-overlay) {
    padding: 0;
  }
  .fs-lyrics :global(.lyrics-page) {
    height: 100%;
    padding: 16px 24px;
  }
  .fs-lyrics :global(.lyr-controls) {
    display: none !important;
  }
  .fs-lyrics :global(.scroll) {
    padding-right: 20px;
  }

  @media (max-height: 780px) {
    .fs-overlay {
      gap: 20px;
      padding: 24px 24px 20px;
    }
    .fs-controls {
      gap: 16px;
    }
    .fs-art :global(.now-art) {
      width: clamp(250px, 42vh, 360px) !important;
    }
  }

  @media (max-height: 640px) {
    .fs-overlay {
      gap: 12px;
      padding: 12px 16px 12px;
    }
    .fs-controls {
      gap: 10px;
    }
    .fs-art :global(.now-art) {
      width: clamp(210px, 38vh, 300px) !important;
    }
    .fs-art :global(.lyr-btn) {
      margin: 4px auto 8px;
    }
  }

  @media (max-width: 640px) {
    .fs-overlay {
      padding: 24px 16px;
    }
    .fs-controls {
      width: 100%;
    }
  }
</style>
