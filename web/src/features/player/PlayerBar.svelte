<script lang="ts">
  import { onMount } from "svelte";
  import { fade } from "svelte/transition";
  import {
    Volume2,
    VolumeOff,
    Expand,
    Shrink,
    PictureInPicture2,
    Heart,
    MicVocal,
    ListMusic,
    Plus,
  } from "lucide-svelte";
  import { getAllWebviewWindows } from "@tauri-apps/api/webviewWindow";
  import { listen } from "@tauri-apps/api/event";
  import { MINI_CLOSED_EVENT } from "@lib/app/mini-sync";
  import { getCurrentTrack, getCurrentTime } from "@state/now-playing.svelte";
  import {
    getCurrentMuted,
    getCurrentVolume,
    toggleMute,
    getLyricsOpen,
    toggleLyrics,
  } from "@state/player.svelte";
  import { applyReplayGain, applySpeed, applyVolume } from "@lib/playback/playback.svelte";
  import { catalogueIdFromPath } from "@state/catalogue.svelte";
  import { getTasteLikedIds, toggleTasteLike } from "@state/taste.svelte";
  import type { CatalogueTrack } from "@lib/api/types";
  import { blobSrc, fmtTime } from "../../lib/util/format";
  import { t, tp } from "@lib/i18n";
  import SeekSlider from "./SeekSlider.svelte";
  import TransportControls from "./TransportControls.svelte";
  import VolumeSlider from "./VolumeSlider.svelte";
  import { getSidePanelOpen, toggleSidePanel } from "@state/side-panel.svelte";
  import { getCurrentPlaylists, saveStreamToPlaylist } from "@state/playlists.svelte";
  import PlaylistPicker from "@components/PlaylistPicker.svelte";
  import { toasts } from "@lib/ui/notch";

  let {
    onOpenPlayer,
    fullscreen = false,
    onToggleFullscreen,
    active = false,
  }: {
    onOpenPlayer: () => void;
    fullscreen?: boolean;
    onToggleFullscreen: () => void;
    active?: boolean;
  } = $props();

  const current = $derived(getCurrentTrack());
  let seekDur = $derived(current?.duration ?? 0);
  let miniOpen = $state(false);
  let pickerTarget = $state<CatalogueTrack | null>(null);
  let pickerBusy = $state(false);

  async function toggleMini(): Promise<void> {
    try {
      const windows = await getAllWebviewWindows();
      const win = windows.find((w) => w.label === "mini");
      if (!win) return;
      const visible = await win.isVisible();
      if (visible) {
        await win.hide();
        miniOpen = false;
        const main = windows.find((w) => w.label === "main");
        if (main) await main.unminimize();
        return;
      }
      await win.show();
      await win.setFocus();
      const main = windows.find((w) => w.label === "main");
      if (main) {
        const minimized = await main.isMinimized();
        if (!minimized) await main.minimize();
      }
      miniOpen = true;
    } catch (e) {
      console.warn("mini toggle failed:", e);
    }
  }

  function openLyrics(): void {
    if (!active) {
      onOpenPlayer();
      if (!getLyricsOpen()) toggleLyrics();
      return;
    }
    toggleLyrics();
  }

  const likedTracks = $derived(getTasteLikedIds());
  const currentCatalogueId = $derived(catalogueIdFromPath(current?.path));
  const currentLiked = $derived(currentCatalogueId ? likedTracks.has(currentCatalogueId) : false);

  function toggleCurrentLike(): void {
    const track = current;
    const id = currentCatalogueId;
    if (!track || !id) return;
    toggleTasteLike({
      id,
      title: track.title,
      artist: track.artist,
      artists: [{ name: track.artist, id: null }],
      album: track.album ? { name: track.album, id: null } : null,
      duration: track.duration > 0 ? track.duration : null,
      cover: track.cover,
      explicit: false,
    } satisfies CatalogueTrack);
  }

  const playlists = $derived(getCurrentPlaylists());

  function openAddToPlaylist(): void {
    const track = current;
    const id = currentCatalogueId;
    if (!track || !id) return;
    pickerTarget = {
      id,
      title: track.title,
      artist: track.artist,
      artists: [{ name: track.artist, id: null }],
      album: track.album ? { name: track.album, id: null } : null,
      duration: track.duration > 0 ? track.duration : null,
      cover: track.cover,
      explicit: false,
    } satisfies CatalogueTrack;
  }

  async function addToExisting(playlistId: string): Promise<void> {
    const target = pickerTarget;
    if (!target || pickerBusy) return;
    pickerBusy = true;
    try {
      await saveStreamToPlaylist(target, playlistId);
      const name = playlists.find((playlist) => playlist.id === playlistId)?.name ?? "";
      toasts.success(tp("library.addedToPlaylist", 1, { n: 1, name }));
    } catch (error) {
      console.warn("catalogue save to playlist failed:", error);
      toasts.error(t("catalogue.saveFailed"));
    } finally {
      pickerBusy = false;
      pickerTarget = null;
    }
  }

  async function createAndAdd(name: string): Promise<void> {
    const target = pickerTarget;
    if (!target || pickerBusy) return;
    pickerBusy = true;
    try {
      const playlist = await saveStreamToPlaylist(target, null, name);
      toasts.success(tp("library.addedToPlaylist", 1, { n: 1, name: playlist.name }));
    } catch (error) {
      console.warn("catalogue save to playlist failed:", error);
      toasts.error(t("catalogue.saveFailed"));
    } finally {
      pickerBusy = false;
      pickerTarget = null;
    }
  }

  function toggleFullscreen(): void {
    onToggleFullscreen();
  }

  onMount(() => {
    applyVolume();
    applySpeed();
    applyReplayGain();

    let disposed = false;
    let offMini: (() => void) | null = null;
    void listen(MINI_CLOSED_EVENT, () => {
      miniOpen = false;
    }).then((fn) => {
      if (disposed) fn();
      else offMini = fn;
    });

    return () => {
      disposed = true;
      offMini?.();
    };
  });
</script>

<div class="player-bar" class:empty={!current}>
  <div class="now-group">
    <button class="now-mini" onclick={onOpenPlayer} aria-label={t("player.openPlayer")}>
      <div class="mini-cover-wrap">
        {#if current?.cover}
          {#key current.id}
            <img
              class="mini-cover"
              use:blobSrc={current.cover}
              alt=""
              draggable="false"
              transition:fade={{ duration: 300 }}
            />
          {/key}
        {:else}
          <div class="mini-cover placeholder" class:empty={!current}>
            {current ? current.title.charAt(0).toUpperCase() : "V"}
          </div>
        {/if}
      </div>
      <div class="mini-meta">
        <span class="mini-kicker">{t("nav.nowPlaying")}</span>
        <span class="mini-title display">
          {current?.title ?? t("player.nothingPlaying")}
        </span>
        <span class="mini-artist mono">
          {#if current?.artist}
            {#each current.artist.split(", ") as artistName, i}
              {#if i > 0}
                <span class="artist-sep">, </span>
              {/if}
              <span class="artist-link">{artistName}</span>
            {/each}
          {:else}
            <span>{t("common.unknownArtist")}</span>
          {/if}
        </span>
      </div>
    </button>

    {#if currentCatalogueId}
      <div class="now-actions">
        <button
          class="now-like"
          class:liked={currentLiked}
          onclick={toggleCurrentLike}
          aria-label={currentLiked ? t("catalogue.unlikeTrack") : t("catalogue.likeTrack")}
        >
          <Heart size={15} stroke-width={2} fill={currentLiked ? "currentColor" : "none"} />
        </button>
        <button class="now-like" onclick={openAddToPlaylist} aria-label={t("common.addToPlaylist")}>
          <Plus size={15} stroke-width={1.5} />
        </button>
      </div>
    {/if}
  </div>

  <div class="center-stack">
    <div class="transport">
      <TransportControls />
    </div>

    <div class="seek-group">
      <span class="time mono">{fmtTime(getCurrentTime())}</span>
      <SeekSlider />
      <span class="time mono">{fmtTime(seekDur)}</span>
    </div>
  </div>

  <div class="bar-right">
    <div class="vol">
      <button
        class="vol-btn"
        onclick={() => {
          toggleMute();
        }}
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
    <button
      class="icon-btn small"
      class:on={active && getLyricsOpen()}
      onclick={openLyrics}
      aria-label={t("player.lyrics")}
      aria-pressed={active && getLyricsOpen()}
    >
      <MicVocal size={12} stroke-width={1.5} />
    </button>
    <button
      class="icon-btn small"
      class:on={getSidePanelOpen()}
      onclick={toggleSidePanel}
      aria-label={t("common.queue")}
      aria-pressed={getSidePanelOpen()}
    >
      <ListMusic size={12} stroke-width={1.5} />
    </button>
    <span class="bar-sep"></span>
    <button
      class="icon-btn small"
      class:on={miniOpen}
      onclick={() => void toggleMini()}
      aria-label={t("player.miniPlayer")}
      aria-pressed={miniOpen}
    >
      <PictureInPicture2 size={12} stroke-width={1.5} />
    </button>
    <button
      class="icon-btn small"
      class:on={fullscreen}
      onclick={toggleFullscreen}
      aria-label={t("player.fullscreen")}
      aria-pressed={fullscreen}
    >
      {#if fullscreen}
        <Shrink size={12} stroke-width={1.5} />
      {:else}
        <Expand size={12} stroke-width={1.5} />
      {/if}
    </button>
  </div>
</div>

{#if pickerTarget}
  <PlaylistPicker
    suggestedName={pickerTarget.album?.name ?? pickerTarget.title}
    trackCount={1}
    {playlists}
    busy={pickerBusy}
    onAddExisting={(id) => void addToExisting(id)}
    onCreate={(name) => void createAndAdd(name)}
    onSkip={() => {
      if (pickerBusy) return;
      pickerTarget = null;
    }}
  />
{/if}

<style>
  .player-bar {
    flex-shrink: 0;
    width: 100%;
    min-width: 0;
    margin: 0;
    padding: 18px 32px;
    background: linear-gradient(
      180deg,
      transparent,
      color-mix(in srgb, var(--accent) 2%, transparent)
    );
    border-top: 1px solid var(--line);
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1.9fr) minmax(0, 1fr);
    align-items: center;
    gap: clamp(8px, 2cqi, 24px);
  }

  .player-bar.empty .transport {
    --tc-idle-opacity: 0.6;
  }

  .player-bar.empty .seek-group,
  .player-bar.empty .bar-right {
    opacity: 0.6;
  }

  .player-bar.empty .mini-title {
    color: var(--dim);
  }

  .now-group {
    min-width: 0;
    max-width: 100%;
    justify-self: start;
    display: flex;
    align-items: center;
    gap: 2px;
  }

  .now-mini {
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0;
    background: none;
    border: none;
    text-align: left;
    cursor: pointer;
    border-radius: var(--radius-md);
  }

  .now-mini:active {
    opacity: 0.85;
  }

  .mini-cover-wrap {
    position: relative;
    z-index: 1;
    flex: 0 0 auto;
    width: 52px;
    height: 52px;
    border-radius: var(--radius-sm);
    background: var(--bg-raise);
    box-shadow:
      0 0 0 1px var(--line-strong),
      var(--shadow-sm);
  }

  .mini-cover {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    border-radius: var(--radius-sm);
    object-fit: cover;
    background: var(--bg-raise);
  }

  .mini-cover.placeholder {
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--placeholder-gradient);
    font-family: var(--font-mono);
    color: var(--faint);
    font-size: 14px;
    line-height: 1;
  }

  .mini-cover.placeholder.empty {
    transform: translateY(-1px);
  }

  .mini-meta {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .mini-kicker {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 8.5px;
    font-weight: 500;
    line-height: 1;
    letter-spacing: 0.22em;
    text-transform: uppercase;
    color: var(--faint);
    white-space: nowrap;
  }

  .mini-title {
    font-size: 14.5px;
    font-weight: 600;
    line-height: 1.2;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    transition: color 0.15s;
  }

  .now-mini:hover .mini-title {
    color: color-mix(in srgb, var(--text) 70%, var(--accent));
  }

  .mini-artist {
    font-size: 11px;
    letter-spacing: 0.04em;
    color: var(--dim);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    display: flex;
    align-items: center;
    gap: 0;
  }

  .artist-link {
    color: var(--dim);
    font: inherit;
    font-size: inherit;
    letter-spacing: inherit;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .artist-sep {
    color: var(--dim);
    font: inherit;
    font-size: inherit;
    letter-spacing: inherit;
  }

  .now-actions {
    display: flex;
    align-items: center;
    gap: 2px;
    margin-left: 4px;
  }

  .now-like {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    padding: 0;
    border: none;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--faint);
    cursor: pointer;
    transition:
      color 0.15s,
      background 0.15s;
  }

  .now-like:hover {
    color: var(--text);
    background: var(--hover-surface);
  }

  .now-like.liked {
    color: var(--accent);
  }

  .center-stack {
    width: 100%;
    max-width: 560px;
    justify-self: center;
    min-width: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
  }

  .transport {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: clamp(6px, 2.4cqi, 16px);
  }

  .seek-group {
    width: 100%;
    min-width: 0;
    margin-top: 6px;
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .time {
    font-size: 10px;
    color: var(--faint);
    min-width: 30px;
    text-align: center;
    font-variant-numeric: tabular-nums;
    letter-spacing: 0.02em;
  }

  .bar-right {
    justify-self: end;
    min-width: 0;
    max-width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .bar-right .icon-btn {
    flex-shrink: 0;
    width: 26px;
    height: 26px;
    border-radius: var(--radius-md);
    border: 1px solid transparent;
    background: none;
    transform: rotate(45deg);
    transition:
      transform 0.15s,
      color 0.15s,
      background 0.15s,
      border-color 0.15s,
      box-shadow 0.15s;
  }

  .bar-right .icon-btn :global(svg) {
    transform: rotate(-45deg);
  }

  .bar-right .icon-btn:hover:not(:disabled) {
    color: var(--text);
    background: var(--hover-surface);
    border-color: var(--hover-border);
    box-shadow: var(--shadow-sm);
  }

  .bar-right .icon-btn.on {
    color: var(--accent);
  }

  .vol {
    width: auto;
    min-width: 0;
    flex-shrink: 1;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 6px;
    color: var(--faint);
    --vol-width: clamp(48px, 5.5cqi, 84px);
  }

  .vol-btn {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 22px;
    height: 22px;
    background: none;
    border: none;
    padding: 0;
    color: var(--faint);
    cursor: pointer;
    transition: color 0.15s;
  }

  .vol-btn:hover {
    color: var(--text);
  }

  .bar-sep {
    flex-shrink: 0;
    width: 1px;
    height: 16px;
    background: var(--line-strong);
    margin: 0 2px;
  }

  @container player (max-width: 960px) {
    .player-bar {
      grid-template-columns: minmax(0, 1fr) auto;
      grid-template-rows: auto auto;
      row-gap: 8px;
      column-gap: 14px;
      padding: 14px 20px;
    }

    .now-group {
      grid-column: 1;
      grid-row: 1;
    }

    .bar-right {
      grid-column: 2;
      grid-row: 1;
    }

    .center-stack {
      grid-column: 1 / -1;
      grid-row: 2;
      max-width: none;
      margin-top: 2px;
    }
  }

  @container player (max-width: 680px) {
    .player-bar {
      padding: 12px 16px;
      column-gap: 10px;
    }

    .mini-cover-wrap {
      width: 48px;
      height: 48px;
    }

    .vol {
      --vol-width: 48px;
      gap: 4px;
    }

    .bar-right {
      gap: 5px;
    }

    .bar-right .icon-btn {
      width: 24px;
      height: 24px;
    }
  }

  @container player (max-width: 480px) {
    .player-bar {
      padding: 10px 12px;
    }

    .now-mini {
      gap: 10px;
    }

    .mini-cover-wrap {
      width: 44px;
      height: 44px;
    }

    .now-actions {
      margin-left: 0;
    }

    .vol {
      display: none;
    }

    .bar-sep {
      display: none;
    }

    .transport :global(.icon-btn.small) {
      display: none;
    }

    .transport {
      gap: 10px;
    }
  }

  @container player (max-width: 400px) {
    .mini-artist {
      display: none;
    }

    .mini-kicker {
      letter-spacing: 0.16em;
    }
  }
</style>
