<script lang="ts">
  import { onMount } from "svelte";
  import { setupApp } from "@lib/app/app-lifecycle";
  import { initControlActions } from "@lib/app/control-actions";
  import { nav, navigate, goBack, goForward, setSidebarOpen } from "@lib/app/app-nav.svelte";
  import { vynl } from "@lib/api/vynl";
  import { getCurrentTrack } from "@state/now-playing.svelte";
  import {
    onLoopChange,
    onLyricsChange,
    onShuffleChange,
    onVolumeChange,
  } from "@state/player.svelte";
  import { getCurrentMiniSnapshot, sendMiniState } from "@lib/app/mini-sync";
  import MiniPlayer from "./features/player/MiniPlayer.svelte";
  import { getCurrentSettings } from "@state/settings.svelte";
  import { t } from "@lib/i18n";
  import { toasts } from "@lib/ui/notch";
  import { setDynamicBgCover } from "@lib/app/theme";
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { toggleShortcutsOverlay } from "@state/shortcuts.svelte";
  import Onboarding from "./features/onboarding/Onboarding.svelte";
  import {
    getCurrentPlaylists,
    getSelectedId,
    refreshPlaylists,
    selectPlaylist,
    reorderPlaylists,
    setCurrentPlaylist,
  } from "@state/playlists.svelte";
  import { showCtx, showRailCtx } from "@lib/app/app-ctx.svelte";
  import { setFailedTracks } from "@state/failed-imports.svelte";
  import { initListenSync, disposeListenSync } from "@state/listen-sync.svelte";
  import type { StreamImportResult } from "@lib/api/types";
  import AppOverlays from "./features/shell/AppOverlays.svelte";
  import AppShell from "./features/shell/AppShell.svelte";
  import RecapModal from "./features/stats/RecapModal.svelte";
  import type { StatsSummary } from "@lib/stats/compute";
  import { getPendingRecap, markRecapSeen } from "@state/stats.svelte";
  import { wasOnboarded } from "@lib/app/onboarding.svelte";

  const isMini = typeof window !== "undefined" && window.location.hash.startsWith("#mini");

  let showFullscreen = $state(false);
  let onboarded = $state(true);
  let profileOpen = $state(false);
  let recap = $state<StatsSummary | null>(null);

  $effect(() => {
    if (isMini) return;
    const t = getCurrentTrack();
    const cover = t?.cover ?? "";
    setDynamicBgCover(!cover ? "" : /^https?:\/\//i.test(cover) ? cover : convertFileSrc(cover));
  });

  let moveToVynlOpen = $state(false);
  let createTarget = $state(false);
  let editTarget = $state<{
    id: string;
    name: string;
    cover: string | null;
  } | null>(null);

  $effect(() => {
    const enabled = getCurrentSettings().discordRpc;
    if (!enabled) void vynl.rpcUpdate(null).catch(() => {});
  });

  $effect(() => {
    if (isMini) return;
    sendMiniState(getCurrentMiniSnapshot());
  });

  onMount(() => {
    if (isMini) return;
    const offVolume = onVolumeChange(() => sendMiniState(getCurrentMiniSnapshot()));
    const offShuffle = onShuffleChange(() => sendMiniState(getCurrentMiniSnapshot()));
    const offLoop = onLoopChange(() => sendMiniState(getCurrentMiniSnapshot()));
    const offLyrics = onLyricsChange(() => sendMiniState(getCurrentMiniSnapshot()));
    return () => {
      offVolume();
      offShuffle();
      offLoop();
      offLyrics();
    };
  });

  const playlists = $derived(getCurrentPlaylists());

  onMount(() => {
    initListenSync();
    return () => disposeListenSync();
  });

  onMount(() => {
    if (isMini) return;
    let dispose: (() => void) | undefined;
    void initControlActions().then((d) => {
      dispose = d;
    });
    return () => dispose?.();
  });

  onMount(() => {
    if (!isMini && wasOnboarded()) recap = getPendingRecap();
  });

  onMount(() =>
    setupApp({
      isMini,
      setOnboarded: (v) => (onboarded = v),
      onToggleFullscreen: () => (showFullscreen = !showFullscreen),
    }),
  );

  async function openPlaylist(id: string): Promise<void> {
    navigate("playlist");
    await selectPlaylist(id);
  }

  function onMovedToVynl(result: StreamImportResult): void {
    setFailedTracks(result.playlist.id, result.unmatched);
    moveToVynlOpen = false;
    setCurrentPlaylist(result.playlist);
    void refreshPlaylists();
    navigate("playlist");
    const name = result.playlist.name;
    if (result.unmatched.length === 0) {
      toasts.success(t("moveToVynl.done", { n: result.matched, name }));
    } else {
      toasts.warning(t("moveToVynl.partialShort", { missed: result.unmatched.length }));
    }
  }

  function newPlaylist(): void {
    createTarget = true;
  }

  function openPlayer(): void {
    navigate("player");
  }

  function openSettings(): void {
    navigate("settings");
  }

  function openStats(): void {
    navigate("stats");
  }

  function openAccount(): void {
    profileOpen = true;
  }

  function openLibrary(): void {
    navigate("library");
    void selectPlaylist(null);
  }

  function openCatalogue(): void {
    navigate("catalogue");
  }

  function openLikedSongs(): void {
    navigate("catalogue:liked");
  }

  function openHome(): void {
    navigate("home");
  }
</script>

{#if isMini}
  <MiniPlayer />
{:else if !onboarded}
  <Onboarding onComplete={() => (onboarded = true)} />
{:else}
  <AppShell
    page={nav.page}
    historyIdx={nav.historyIdx}
    historyLength={nav.history.length}
    sidebarOpen={nav.sidebarOpen}
    {playlists}
    selectedId={getSelectedId()}
    {showFullscreen}
    onBack={goBack}
    onForward={goForward}
    onHome={openHome}
    onToggleSidebar={() => setSidebarOpen(!nav.sidebarOpen)}
    onShowShortcuts={toggleShortcutsOverlay}
    onLibrary={openLibrary}
    onCatalogue={openCatalogue}
    onPlayer={openPlayer}
    onStats={openStats}
    onSettings={openSettings}
    onProfile={openAccount}
    onNewPlaylist={newPlaylist}
    onMoveToVynl={() => (moveToVynlOpen = true)}
    onOpenPlaylist={(id) => void openPlaylist(id)}
    onOpenLikedSongs={openLikedSongs}
    onShowCtx={showCtx}
    onShowRailCtx={showRailCtx}
    onReorderPlaylists={(fromId, toId) => void reorderPlaylists(fromId, toId)}
    onNavigate={navigate}
    onOpenPlayer={openPlayer}
    onToggleFullscreen={() => (showFullscreen = !showFullscreen)}
  />

  <AppOverlays
    bind:showFullscreen
    bind:profileOpen
    bind:moveToVynlOpen
    bind:createTarget
    bind:editTarget
    onNavigate={navigate}
    {onMovedToVynl}
    onNewPlaylist={newPlaylist}
  />

  {#if recap}
    <RecapModal
      summary={recap}
      onClose={() => {
        if (recap) markRecapSeen(recap.year);
        recap = null;
      }}
    />
  {/if}
{/if}
