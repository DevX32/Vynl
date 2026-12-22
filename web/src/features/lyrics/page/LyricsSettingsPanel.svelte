<script lang="ts">
  import { ClipboardPaste, Keyboard, RotateCcw, Search } from "lucide-svelte";
  import { cubicOut } from "svelte/easing";
  import { fly } from "svelte/transition";
  import { t } from "@lib/i18n";

  let {
    settingsEl = $bindable<HTMLDivElement | undefined>(),
    autoScroll,
    showRomanization,
    showTranslation,
    hasRoman,
    hasResult,
    onAutoScroll,
    onRomanization,
    onTranslation,
    onSearch,
    onPaste,
    onReset,
    onHelp,
  }: {
    settingsEl?: HTMLDivElement;
    autoScroll: boolean;
    showRomanization: boolean;
    showTranslation: boolean;
    hasRoman: boolean;
    hasResult: boolean;
    onAutoScroll: () => void;
    onRomanization: () => void;
    onTranslation: () => void;
    onSearch: () => void;
    onPaste: () => void;
    onReset: () => void;
    onHelp: () => void;
  } = $props();
</script>

<div
  class="lyr-settings"
  bind:this={settingsEl}
  transition:fly={{ x: 6, duration: 150, easing: cubicOut }}
>
  <div class="settings-row">
    <span class="settings-label mono">
      {t("lyrics.autoScroll")}
    </span>
    <button
      class="mini-switch"
      class:on={autoScroll}
      onclick={onAutoScroll}
      aria-label={t("lyrics.toggleAutoScroll")}
    >
      <span></span>
    </button>
  </div>
  {#if hasRoman}
    <div class="settings-row">
      <span class="settings-label mono">
        {t("lyrics.romanization")}
      </span>
      <button
        class="mini-switch"
        class:on={showRomanization}
        onclick={onRomanization}
        aria-label={t("lyrics.toggleRomanization")}
      >
        <span></span>
      </button>
    </div>
  {/if}
  <div class="settings-row">
    <span class="settings-label mono">
      {t("lyrics.translation")}
    </span>
    <button
      class="mini-switch"
      class:on={showTranslation}
      onclick={onTranslation}
      aria-label={t("lyrics.toggleTranslation")}
    >
      <span></span>
    </button>
  </div>
  <div class="settings-row">
    <button class="btn-ghost settings-action mono" onclick={onSearch}>
      <Search size={13} stroke-width={1.5} />
      {t("common.search")}
    </button>
  </div>
  <div class="settings-row">
    <button class="btn-ghost settings-action mono" onclick={onPaste}>
      <ClipboardPaste size={13} stroke-width={1.5} />
      {t("lyrics.paste")}
    </button>
  </div>
  {#if hasResult}
    <div class="settings-row">
      <button class="btn-ghost settings-action mono" onclick={onReset}>
        <RotateCcw size={13} stroke-width={1.5} />
        {t("lyrics.resetLyrics")}
      </button>
    </div>
  {/if}
  <div class="settings-row">
    <button class="btn-ghost settings-action mono" onclick={onHelp}>
      <Keyboard size={13} stroke-width={1.5} />
      {t("lyrics.shortcuts")}
    </button>
  </div>
</div>

<style>
  .lyr-settings {
    position: absolute;
    top: 50%;
    right: calc(100% + 10px);
    translate: 0 -50%;
    z-index: 30;
    min-width: 190px;
    background: var(--surface);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
    padding: 6px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    box-shadow: var(--shadow-md);
  }
  .settings-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 7px 8px;
    border-radius: var(--radius-sm);
    transition: background 0.12s;
  }
  .settings-row:hover {
    background: var(--hover-surface);
  }
  .settings-label {
    font-size: 10.5px;
    letter-spacing: 0.05em;
    color: var(--dim);
  }
  .mini-switch {
    width: 28px;
    height: 15px;
    border-radius: var(--radius-sm);
    background: var(--line-strong);
    border: none;
    padding: 0;
    cursor: pointer;
    position: relative;
    transition: background 0.15s;
  }
  .mini-switch span {
    position: absolute;
    top: 2px;
    left: 2px;
    width: 11px;
    height: 11px;
    border-radius: var(--radius-xs);
    background: var(--faint);
    transition:
      transform 0.15s var(--ease-out),
      background 0.15s;
  }
  .mini-switch.on {
    background: var(--accent-soft);
  }
  .mini-switch.on span {
    transform: translateX(13px);
    background: var(--accent);
  }

  .btn-ghost {
    background: none;
    border: none;
    color: var(--dim);
    font-size: 11px;
    letter-spacing: 0.05em;
    cursor: pointer;
    transition: color 0.15s;
  }
  .btn-ghost:hover {
    color: var(--accent);
  }
  .settings-action {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 9px;
    text-align: left;
  }
  .settings-action :global(svg) {
    color: var(--faint);
    flex-shrink: 0;
    transition: color 0.15s;
  }
  .btn-ghost.settings-action:hover :global(svg) {
    color: var(--accent);
  }

  @media (prefers-reduced-motion: reduce) {
    .mini-switch span {
      transition: none !important;
      animation: none !important;
    }
  }
</style>
