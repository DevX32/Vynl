<script lang="ts">
  import { fade } from "svelte/transition";
  import { blobSrc, fmtTime } from "@lib/util/format";
  import { t } from "@lib/i18n";
  import type { MiniSyncState } from "@lib/api/types";

  type Props = {
    track: MiniSyncState["track"];
    menuOpen: boolean;
    lyricsOpen: boolean;
    activeLyric: string;
    lyricsLoaded: boolean;
    hasLyricLines: boolean;
    displayTime: number;
    duration: number;
  };

  let {
    track,
    menuOpen,
    lyricsOpen,
    activeLyric,
    lyricsLoaded,
    hasLyricLines,
    displayTime,
    duration,
  }: Props = $props();
</script>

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

{#if lyricsOpen && !menuOpen && track && (activeLyric || (lyricsLoaded && !hasLyricLines))}
  <div class="mini-lyric" aria-hidden="true">
    {#key activeLyric || "no-lyrics"}
      <span class="mini-lyric-text" in:fade={{ duration: 220 }} out:fade={{ duration: 140 }}>
        {activeLyric || t("lyrics.noLyricsFound")}
      </span>
    {/key}
  </div>
{/if}

{#if track}
  <div class="time mono" aria-hidden="true">
    <span>{fmtTime(displayTime)}</span>
    <span class="time-sep">/</span>
    <span class="time-total">{fmtTime(duration)}</span>
  </div>
{/if}

<style>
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

  :global(.mini:hover) .time {
    opacity: 1;
    visibility: visible;
  }

  :global(.mini.menu-open) .time {
    opacity: 0;
    visibility: hidden;
  }

  .time-sep {
    color: var(--faint);
  }

  .time-total {
    color: var(--faint);
  }
</style>
