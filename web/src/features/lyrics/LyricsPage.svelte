<script lang="ts">
  import { Copy, Settings2, X } from "lucide-svelte";
  import { fade } from "svelte/transition";
  import { t, getLocale } from "@lib/i18n";
  import { vynl } from "@lib/api/vynl";
  import {
    getCurrentId,
    getCurrentTrack,
    getIsTrackPlaying,
    seekTo,
  } from "@state/now-playing.svelte";
  import {
    getLyricsActiveIndex,
    getLyricsError,
    getLyricsLines,
    getLyricsLoading,
    getLyricsResult,
    getLyricsSynced,
    isInstrumental,
    loadLyrics,
    resetLyrics,
    translateCurrentLyrics,
  } from "@state/lyrics.svelte";
  import { startClock, stopClock } from "@state/media-clock.svelte";
  import { toggleLyrics } from "@state/player.svelte";
  import NowPlayingArt from "../player/NowPlayingArt.svelte";
  import LyricsHelpOverlay from "./LyricsHelpOverlay.svelte";
  import LyricsPasteOverlay from "./LyricsPasteOverlay.svelte";
  import ModalShell from "@components/ModalShell.svelte";
  import LyricsSearchOverlay from "./LyricsSearchOverlay.svelte";
  import DiamondButton from "@components/DiamondButton.svelte";
  import LyricsBody from "./page/LyricsBody.svelte";
  import LyricsSettingsPanel from "./page/LyricsSettingsPanel.svelte";
  import LyricsSelectionBar from "./page/LyricsSelectionBar.svelte";
  import {
    prefersReducedMotion,
    readAutoScroll,
    readRomanization,
    readTranslation,
    targetScrollTop,
    writeAutoScroll,
    writeRomanization,
    writeTranslation,
  } from "./page/lyricsPageUtils";

  let {
    onclose,
    fullscreen = false,
    artLyricsButton = false,
  }: { onclose: () => void; fullscreen?: boolean; artLyricsButton?: boolean } = $props();
  type Overlay = "help" | "search" | "paste" | null;

  let container = $state<HTMLDivElement>();
  let lineEls = $state<HTMLElement[]>([]);
  let settingsEl = $state<HTMLDivElement>();
  let settingsOpen = $state(false);
  let overlay = $state<Overlay>(null);
  let selected = $state<number[]>([]);
  let autoScroll = $state(readAutoScroll());
  let showRomanization = $state(readRomanization());
  let showTranslation = $state(readTranslation());
  let toast = $state("");

  let toastTimer: ReturnType<typeof setTimeout> | null = null;
  let resumeTimer: ReturnType<typeof setTimeout> | null = null;
  let userHold = false;
  let lastTrackId: string | null = null;
  let lastScrolledIndex = -1;
  let pendingInitial = true;

  const np = $derived(getCurrentTrack());
  const lines = $derived(getLyricsLines());
  const activeIndex = $derived(getLyricsActiveIndex());
  const synced = $derived(getLyricsSynced());
  const loading = $derived(getLyricsLoading());
  const result = $derived(getLyricsResult());
  const error = $derived(getLyricsError());
  const playing = $derived(getIsTrackPlaying());
  const hasRoman = $derived(lines.some((l) => !!l.roman && l.roman.trim() !== ""));
  const hasContent = $derived(lines.some((l) => l.text.trim() !== "" && !isInstrumental(l.text)));
  const allInstrumental = $derived(lines.length > 0 && lines.every((l) => isInstrumental(l.text)));

  function setAutoScroll(value: boolean): void {
    autoScroll = value;
    writeAutoScroll(value);
    if (value) {
      userHold = false;
      lastScrolledIndex = -1;
    }
  }
  function setRomanization(value: boolean): void {
    showRomanization = value;
    writeRomanization(value);
  }
  function setTranslation(value: boolean): void {
    showTranslation = value;
    writeTranslation(value);
  }

  function showToast(message: string): void {
    toast = message;
    if (toastTimer) clearTimeout(toastTimer);
    toastTimer = setTimeout(() => (toast = ""), 1600);
  }

  function copy(
    text: string,
    key = "lyrics.copied",
    values: Record<string, string | number> = {},
  ): void {
    vynl
      .copyText(text)
      .then(() => showToast(t(key, values)))
      .catch(() => showToast(t("lyrics.copyFailed")));
  }

  function clearUserHold(): void {
    userHold = false;
    if (resumeTimer) {
      clearTimeout(resumeTimer);
      resumeTimer = null;
    }
  }

  function noteUserScroll(): void {
    if (!synced || !autoScroll) return;
    userHold = true;
    if (resumeTimer) clearTimeout(resumeTimer);
    resumeTimer = setTimeout(() => {
      userHold = false;
      resumeTimer = null;
      lastScrolledIndex = -1;
    }, 3500);
  }

  function lineEl(index: number): HTMLElement | null {
    return (
      lineEls[index] ?? container?.querySelector<HTMLElement>(`[data-line="${index}"]`) ?? null
    );
  }

  function scrollToIndex(index: number, smooth: boolean): boolean {
    if (index < 0) return false;
    const c = container;
    const el = lineEl(index);
    if (!c || !el) return false;
    const cRect = c.getBoundingClientRect();
    const eRect = el.getBoundingClientRect();
    const currentCenter = eRect.top - cRect.top + c.scrollTop + eRect.height / 2;
    const top = Math.max(
      0,
      Math.min(currentCenter - c.clientHeight * 0.32, Math.max(0, c.scrollHeight - c.clientHeight)),
    );
    if (Math.abs(top - c.scrollTop) < 2) return true;
    if (!smooth || prefersReducedMotion()) c.scrollTop = top;
    else c.scrollTo({ top, behavior: "smooth" });
    return true;
  }

  $effect(() => {
    const id = getCurrentId();
    if (id === lastTrackId) return;
    lastTrackId = id;
    selected = [];
    overlay = null;
    settingsOpen = false;
    pendingInitial = true;
    lastScrolledIndex = -1;
    clearUserHold();
    loadLyrics(id);
  });

  $effect(() => {
    if (!playing || lines.length === 0) return;
    startClock();
    return () => stopClock();
  });

  $effect(() => {
    result;
    getCurrentId();
    pendingInitial = true;
    lastScrolledIndex = -1;
  });

  $effect(() => {
    if (showTranslation && result && lines.length > 0) void translateCurrentLyrics(getLocale());
  });

  $effect(() => {
    if (!autoScroll || activeIndex < 0 || userHold) return;
    if (pendingInitial) {
      let tries = 0;
      let raf = 0;
      const attempt = () => {
        if (scrollToIndex(activeIndex, false)) {
          pendingInitial = false;
          lastScrolledIndex = activeIndex;
          return;
        }
        if (tries++ < 20) raf = requestAnimationFrame(attempt);
      };
      raf = requestAnimationFrame(attempt);
      return () => cancelAnimationFrame(raf);
    }
    if (activeIndex === lastScrolledIndex) return;
    if (scrollToIndex(activeIndex, true)) lastScrolledIndex = activeIndex;
  });

  $effect(() => () => {
    if (toastTimer) clearTimeout(toastTimer);
    if (resumeTimer) clearTimeout(resumeTimer);
  });

  $effect(() => {
    if (!settingsOpen) return;
    const onDown = (e: PointerEvent) => {
      const target = e.target as HTMLElement;
      if (settingsEl?.contains(target) || target.closest(".diamond-btn")) return;
      settingsOpen = false;
    };
    document.addEventListener("pointerdown", onDown);
    return () => document.removeEventListener("pointerdown", onDown);
  });

  $effect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented || overlay) return;
      if (settingsOpen) {
        e.preventDefault();
        settingsOpen = false;
      }
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  });

  function onLineClick(e: MouseEvent, i: number): void {
    e.stopPropagation();
    if (e.ctrlKey || e.metaKey) {
      selected = selected.includes(i)
        ? selected.filter((x) => x !== i)
        : [...selected, i].sort((a, b) => a - b);
      return;
    }
    const line = lines[i];
    if (synced && line?.time >= 0) {
      seekTo(line.time);
      return;
    }
    selected = selected.length === 1 && selected[0] === i ? [] : [i];
  }

  function onLineContextMenu(e: MouseEvent, i: number): void {
    const text = lines[i]?.text;
    if (!text) return;
    e.preventDefault();
    copy(text);
  }

  function clearSelection(e: PointerEvent): void {
    const target = e.target as HTMLElement;
    if (target.closest(".line") || e.ctrlKey || e.metaKey) return;
    selected = [];
  }

  function copyAll(): void {
    const text = lines
      .map((l) => l.text.trim())
      .filter(Boolean)
      .join("\n\n");
    if (text) copy(text, "lyrics.copiedAll", { n: lines.filter((l) => l.text.trim()).length });
  }

  function copySelected(): void {
    const text = selected
      .map((i) => lines[i]?.text?.trim())
      .filter((v): v is string => !!v)
      .join("\n\n");
    if (text)
      copy(text, "lyrics.copiedN", {
        n: selected.length,
        unit: selected.length === 1 ? t("lyrics.line") : t("lyrics.lines"),
      });
  }

  function open(next: Exclude<Overlay, null>): void {
    overlay = next;
    settingsOpen = false;
  }
</script>

{#snippet modal(title: string, close: () => void, body: import("svelte").Snippet)}
  <ModalShell {title} ariaLabel={title} onClose={close} panelClass="lyrics-modal">
    <div class="modal-body">
      {@render body()}
    </div>
  </ModalShell>
{/snippet}

<section class="lyrics-page" class:fullscreen>
  {#if np}
    {#if fullscreen}
      <aside class="art-col">
        <NowPlayingArt
          current={np}
          {playing}
          playError={null}
          scanning={false}
          lyricsOpen={true}
          onToggleLyrics={toggleLyrics}
          showLyricsButton={artLyricsButton}
        />
      </aside>
    {/if}

    <div class="main-col">
      <div class="lyr-controls">
        <DiamondButton label={t("lyrics.copyAllLyrics")} onclick={copyAll} disabled={!hasContent}>
          <Copy size={14} stroke-width={1.5} />
        </DiamondButton>
        <DiamondButton
          label={t("common.settings")}
          onclick={() => (settingsOpen = !settingsOpen)}
          active={settingsOpen}
        >
          <Settings2 size={14} stroke-width={1.5} />
        </DiamondButton>
        <DiamondButton label={t("lyrics.closeLyrics")} onclick={onclose}>
          <X size={14} stroke-width={1.5} />
        </DiamondButton>

        {#if settingsOpen}
          <LyricsSettingsPanel
            bind:settingsEl
            {autoScroll}
            {showRomanization}
            {showTranslation}
            {hasRoman}
            hasResult={!!result}
            onAutoScroll={() => setAutoScroll(!autoScroll)}
            onRomanization={() => setRomanization(!showRomanization)}
            onTranslation={() => setTranslation(!showTranslation)}
            onSearch={() => open("search")}
            onPaste={() => open("paste")}
            onReset={async () => {
              settingsOpen = false;
              await resetLyrics();
            }}
            onHelp={() => open("help")}
          />
        {/if}
      </div>

      <LyricsBody
        bind:container
        bind:lineEls
        {lines}
        {activeIndex}
        {synced}
        {loading}
        {result}
        {error}
        {playing}
        {allInstrumental}
        {showRomanization}
        {showTranslation}
        {selected}
        onUserScroll={noteUserScroll}
        onClearSelection={clearSelection}
        {onLineClick}
        {onLineContextMenu}
        onRetry={() => loadLyrics(getCurrentId(), true)}
        onOpenSearch={() => open("search")}
        onOpenPaste={() => open("paste")}
      />

      {#if selected.length > 0}
        <LyricsSelectionBar
          {selected}
          {lines}
          onCopy={copySelected}
          onClear={() => (selected = [])}
        />
      {/if}
    </div>

    {#if overlay === "help"}{@render modal(
        t("lyrics.helpTitle"),
        () => (overlay = null),
        helpBody,
      )}{/if}
    {#if overlay === "search"}{@render modal(
        t("lyrics.searchLyrics"),
        () => (overlay = null),
        searchBody,
      )}{/if}
    {#if overlay === "paste"}{@render modal(
        t("lyrics.pasteLyrics"),
        () => (overlay = null),
        pasteBody,
      )}{/if}

    {#if toast}
      <div class="toast mono" transition:fade={{ duration: 120 }}>{toast}</div>
    {/if}
  {:else}
    <div class="empty">
      <div class="empty-title display">{t("player.nothingPlaying")}</div>
      <div class="empty-sub mono">{t("lyrics.playToSee")}</div>
    </div>
  {/if}
</section>

{#snippet helpBody()}<LyricsHelpOverlay />{/snippet}
{#snippet searchBody()}<LyricsSearchOverlay onClose={() => (overlay = null)} />{/snippet}
{#snippet pasteBody()}<LyricsPasteOverlay onClose={() => (overlay = null)} />{/snippet}

<style>
  :root {
    --ease-out: cubic-bezier(0.22, 1, 0.36, 1);
  }

  .lyrics-page {
    position: relative;
    height: 100%;
    min-height: 0;
    display: flex;
    gap: 20px;
    padding: 20px 0;
  }

  .lyrics-page.fullscreen {
    padding: 24px;
    gap: 24px;
  }

  .art-col {
    width: 360px;
    flex: 0 0 auto;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .art-col :global(.now) {
    padding: 0;
  }
  .art-col :global(.now-art) {
    width: clamp(240px, 33vh, 360px);
    margin: 0;
  }

  .main-col {
    position: relative;
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .lyr-controls {
    position: absolute;
    right: 0;
    top: 50%;
    transform: translateY(-50%);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    z-index: 20;
  }

  :global(.lyrics-modal) {
    width: min(440px, calc(100vw - 40px));
    max-height: min(80vh, 640px);
  }
  .modal-body {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 18px;
    overflow-y: auto;
  }

  .toast {
    position: absolute;
    left: 50%;
    bottom: 56px;
    transform: translateX(-50%);
    z-index: 50;
    padding: 8px 18px;
    font-size: 10.5px;
    letter-spacing: 0.05em;
    color: var(--text);
    background: var(--bg-raise);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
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
  .empty-sub {
    font-size: 11px;
  }

  @media (max-width: 900px) {
    .art-col {
      display: none;
    }
  }
</style>
