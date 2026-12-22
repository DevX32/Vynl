<script lang="ts">
  import { Library, Compass, Music2, ChartNoAxesColumn } from "lucide-svelte";
  import { t } from "@lib/i18n";
  import type { Page, PlaylistMeta } from "@lib/api/types";
  import SidebarPlaylistRail from "./sidebar/SidebarPlaylistRail.svelte";
  import SidebarProfileMenu from "./sidebar/SidebarProfileMenu.svelte";

  let {
    page,
    sidebarOpen,
    playlists,
    selectedId,
    onLibrary,
    onCatalogue,
    onPlayer,
    onStats,
    onSettings,
    onProfile,
    onNewPlaylist,
    onMoveToVynl,
    onOpenPlaylist,
    onShowCtx,
    onShowRailCtx,
    onReorderPlaylists,
    onOpenLikedSongs,
  }: {
    page: Page;
    sidebarOpen: boolean;
    playlists: PlaylistMeta[];
    selectedId: string | null;
    onLibrary: () => void;
    onCatalogue: () => void;
    onPlayer: () => void;
    onStats: () => void;
    onSettings: () => void;
    onProfile: () => void;
    onNewPlaylist: () => void;
    onMoveToVynl: () => void;
    onOpenPlaylist: (id: string) => void;
    onShowCtx: (e: MouseEvent, id: string, name: string) => void;
    onShowRailCtx: (e: MouseEvent) => void;
    onReorderPlaylists: (fromId: string, toId: string) => void;
    onOpenLikedSongs: () => void;
  } = $props();

  const catalogueActive = $derived(
    page === "catalogue" || (page.startsWith("catalogue:") && page !== "catalogue:liked"),
  );
</script>

<nav class="sidebar" class:collapsed={!sidebarOpen} aria-label={t("nav.mainNavigation")}>
  <div class="nav-group">
    <button class="nav-link" class:active={page === "library"} onclick={onLibrary}>
      <span class="nav-icon"><Library size={15} stroke-width={1.5} /></span>
      <span class="nav-label">{t("common.library")}</span>
    </button>
    <button class="nav-link" class:active={catalogueActive} onclick={onCatalogue}>
      <span class="nav-icon"><Compass size={15} stroke-width={1.5} /></span>
      <span class="nav-label">{t("common.browse")}</span>
    </button>
    <button class="nav-link" class:active={page === "player"} onclick={onPlayer}>
      <span class="nav-icon"><Music2 size={15} stroke-width={1.5} /></span>
      <span class="nav-label">{t("nav.nowPlaying")}</span>
    </button>
    <button class="nav-link" class:active={page === "stats"} onclick={onStats}>
      <span class="nav-icon"><ChartNoAxesColumn size={15} stroke-width={1.5} /></span>
      <span class="nav-label">{t("nav.statistics")}</span>
    </button>
  </div>

  <SidebarPlaylistRail
    {page}
    {sidebarOpen}
    {playlists}
    {selectedId}
    {onNewPlaylist}
    {onMoveToVynl}
    {onOpenPlaylist}
    {onShowCtx}
    {onShowRailCtx}
    {onReorderPlaylists}
    {onOpenLikedSongs}
  />

  <SidebarProfileMenu {sidebarOpen} {onSettings} {onProfile} />
</nav>

<style>
  .sidebar {
    --cover: 44px;
    --icon: 18px;
    --pad: 6px;
    --collapsed-w: 60px;
    --axis: calc(var(--collapsed-w) / 2);
    --nav-pad-x: calc(var(--axis) - var(--pad) - var(--icon) / 2);
    --rail-pad-x: calc(var(--axis) - var(--pad) - var(--cover) / 2);

    width: 250px;
    flex-shrink: 0;
    padding: 14px var(--pad) 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    transition: width 0.22s ease;
    background: none;
    border-right: 1px solid var(--line);
    position: relative;
    overflow: hidden;
  }

  .sidebar.collapsed {
    width: var(--collapsed-w);
    padding-inline: 4px;
  }

  .sidebar.collapsed .nav-label {
    display: none;
  }

  .sidebar.collapsed .nav-link {
    width: calc(var(--icon) + var(--nav-pad-x) * 2);
    margin-inline: auto;
  }

  .nav-group {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 2px 0 6px;
    border-bottom: 1px solid var(--line);
  }

  .nav-link {
    position: relative;
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 9px var(--nav-pad-x);
    border-radius: var(--radius-sm);
    color: var(--dim);
    text-align: left;
    transition:
      color 0.15s,
      background 0.15s;
  }

  .nav-link:hover {
    color: var(--text);
    background: var(--bg-raise);
  }

  .nav-link.active {
    color: var(--text);
    background: var(--bg-raise);
  }

  .nav-icon {
    display: flex;
    align-items: center;
    justify-content: center;
    width: var(--icon);
    flex-shrink: 0;
    color: inherit;
  }

  .nav-icon :global(svg) {
    display: block;
  }

  .nav-label {
    flex: 1;
    min-width: 0;
    font-size: 11px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  @container player (max-width: 620px) {
    .sidebar {
      --cover: 36px;
      --pad: 4px;
      --collapsed-w: 50px;
      width: 200px;
    }

    .sidebar.collapsed {
      width: var(--collapsed-w);
    }
  }

  @container player (max-width: 420px) {
    .sidebar {
      --cover: 32px;
      --pad: 4px;
      --collapsed-w: 44px;
      width: 180px;
      padding-top: 10px;
      padding-bottom: 8px;
    }

    .sidebar.collapsed {
      width: var(--collapsed-w);
    }

    .nav-link {
      padding-block: 7px;
      gap: 8px;
    }

    .nav-label {
      font-size: 10px;
    }
  }
</style>
