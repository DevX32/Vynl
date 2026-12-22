<script lang="ts">
  import { ClipboardPaste, Search } from "lucide-svelte";
  import { fade } from "svelte/transition";
  import { t } from "@lib/i18n";
  import type { LyricLine } from "@state/lyrics.svelte";
  import type { LyricsResult } from "@lib/api/types";
  import LyricsLines from "./LyricsLines.svelte";

  let {
    container = $bindable<HTMLDivElement | undefined>(),
    lineEls = $bindable<HTMLElement[]>([]),
    lines,
    activeIndex,
    synced,
    loading,
    result,
    error,
    playing,
    allInstrumental,
    showRomanization,
    showTranslation,
    selected,
    onUserScroll,
    onClearSelection,
    onLineClick,
    onLineContextMenu,
    onRetry,
    onOpenSearch,
    onOpenPaste,
  }: {
    container?: HTMLDivElement;
    lineEls?: HTMLElement[];
    lines: LyricLine[];
    activeIndex: number;
    synced: boolean;
    loading: boolean;
    result: LyricsResult | null;
    error: string | null;
    playing: boolean;
    allInstrumental: boolean;
    showRomanization: boolean;
    showTranslation: boolean;
    selected: number[];
    onUserScroll: () => void;
    onClearSelection: (e: PointerEvent) => void;
    onLineClick: (e: MouseEvent, i: number) => void;
    onLineContextMenu: (e: MouseEvent, i: number) => void;
    onRetry: () => void;
    onOpenSearch: () => void;
    onOpenPaste: () => void;
  } = $props();
</script>

<div
  class="scroll"
  class:synced
  class:paused={!playing}
  bind:this={container}
  role="presentation"
  onpointerdown={onClearSelection}
  onwheel={onUserScroll}
  ontouchmove={onUserScroll}
>
  {#if loading && lines.length === 0}
    <div
      class="empty"
      transition:fade={{ duration: 120 }}
      role="status"
      aria-label={t("lyrics.loadingLyrics")}
    >
      <div class="skeleton" aria-hidden="true">
        {#each { length: 6 } as _, i (i)}
          <div class="skeleton-line" style:--w={`${70 - (i % 3) * 12}%`}></div>
        {/each}
      </div>
    </div>
  {:else if !result && error}
    <div class="empty empty-state" transition:fade={{ duration: 120 }}>
      <div class="empty-title display">{t("lyrics.loadFailed")}</div>
      <div class="empty-actions">
        <button class="empty-btn ghost mono" onclick={onRetry}>
          {t("common.retry")}
        </button>
      </div>
    </div>
  {:else if !result}
    <div class="empty empty-state" transition:fade={{ duration: 120 }}>
      <div class="empty-title display">{t("lyrics.noLyricsFound")}</div>
      <div class="empty-actions">
        <button class="empty-btn ghost mono" onclick={onRetry}>
          {t("common.retry")}
        </button>
        <button class="empty-btn ghost mono" onclick={onOpenSearch}>
          <Search size={14} stroke-width={1.5} />
          {t("lyrics.searchLyrics")}
        </button>
        <button class="empty-btn ghost mono" onclick={onOpenPaste}>
          <ClipboardPaste size={14} stroke-width={1.5} />
          {t("lyrics.paste")}
        </button>
      </div>
    </div>
  {:else if lines.length === 0}
    <div class="empty mono" transition:fade={{ duration: 120 }}>
      {t("lyrics.emptyLyricsFile")}
    </div>
  {:else if allInstrumental}
    <div class="empty empty-state" transition:fade={{ duration: 120 }}>
      <div class="empty-title display">{t("lyrics.instrumental")}</div>
    </div>
  {:else}
    <LyricsLines
      bind:lineEls
      {lines}
      {activeIndex}
      {synced}
      {showRomanization}
      {showTranslation}
      {selected}
      {onLineClick}
      {onLineContextMenu}
    />
  {/if}
</div>

<style>
  .scroll {
    --fade-top: 56px;
    --fade-bottom: 64px;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overflow-x: hidden;
    scrollbar-width: none;
    padding: calc(var(--fade-top) + 36px) 52px 12vh 20px;
    mask-image: linear-gradient(
      to bottom,
      transparent 0,
      transparent 12px,
      black var(--fade-top),
      black calc(100% - var(--fade-bottom)),
      transparent 100%
    );
    -webkit-mask-image: linear-gradient(
      to bottom,
      transparent 0,
      transparent 12px,
      black var(--fade-top),
      black calc(100% - var(--fade-bottom)),
      transparent 100%
    );
  }
  .scroll::-webkit-scrollbar {
    display: none;
  }
  .scroll.synced {
    padding-bottom: 18vh;
  }
  .scroll.paused :global(.dots span) {
    animation-play-state: paused;
  }

  .empty {
    margin: auto;
    text-align: center;
    color: var(--faint);
    font-size: 11.5px;
  }
  .empty-title {
    font-size: 20px;
    color: var(--dim);
    margin-bottom: 6px;
  }
  .empty-state {
    position: relative;
    z-index: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 18px;
    padding: 24px 16px;
  }
  .empty-state .empty-title {
    font-size: 24px;
    font-weight: 600;
    color: var(--text);
    letter-spacing: -0.02em;
    margin: 0;
  }
  .empty-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    justify-content: center;
  }
  .empty-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 10px 18px;
    border-radius: var(--radius-sm);
    font-size: 12px;
    letter-spacing: 0.03em;
    cursor: pointer;
    transition:
      color 0.15s,
      border-color 0.15s,
      background 0.15s,
      transform 0.1s;
  }
  .empty-btn:active {
    transform: translateY(1px);
  }
  .empty-btn.ghost {
    color: var(--dim);
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid rgba(255, 255, 255, 0.08);
  }
  .empty-btn.ghost:hover {
    color: var(--text);
    background: rgba(255, 255, 255, 0.08);
    border-color: rgba(255, 255, 255, 0.14);
  }
  .empty-btn.ghost :global(svg) {
    color: var(--faint);
    transition: color 0.15s;
  }
  .empty-btn.ghost:hover :global(svg) {
    color: var(--text);
  }
  .skeleton {
    width: 100%;
    max-width: 560px;
    margin: 8px auto;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .skeleton-line {
    height: 18px;
    width: var(--w, 70%);
    margin: 0 auto;
    border-radius: 6px;
    background: var(--bg-raise);
    animation: skel-pulse 1.2s ease-in-out infinite;
  }
  @keyframes skel-pulse {
    0%,
    100% {
      opacity: 0.45;
    }
    50% {
      opacity: 0.85;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .skeleton-line {
      animation: none;
    }
  }
</style>
