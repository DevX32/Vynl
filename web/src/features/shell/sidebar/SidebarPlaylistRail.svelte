<script lang="ts">
  import { Disc3, Plus, Heart, Import } from "lucide-svelte";
  import { blobSrc } from "@lib/util/format";
  import { t } from "@lib/i18n";
  import { getPlaylistCovers, markCoverFailed } from "@state/playlists.svelte";
  import { useDragList } from "@lib/ui/drag-list.svelte";
  import { getLikedTracks } from "@state/taste.svelte";
  import type { Page, PlaylistMeta } from "@lib/api/types";

  let {
    page,
    sidebarOpen,
    playlists,
    selectedId,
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
    onNewPlaylist: () => void;
    onMoveToVynl: () => void;
    onOpenPlaylist: (id: string) => void;
    onShowCtx: (e: MouseEvent, id: string, name: string) => void;
    onShowRailCtx: (e: MouseEvent) => void;
    onReorderPlaylists: (fromId: string, toId: string) => void;
    onOpenLikedSongs: () => void;
  } = $props();

  let railSnapshot: typeof playlists | undefined = $state(undefined);
  const railList = $derived(railSnapshot ?? playlists);
  const { drag, start, shouldSkipClick } = useDragList({
    pathAt: (_section, idx) => railList[idx]?.id,
    onReorder: (fromId, toId) => onReorderPlaylists(fromId, toId),
    rowSelector: () => ".rail-item[data-playlist]",
  });

  $effect(() => {
    if (!drag.dragging && railSnapshot) {
      railSnapshot = undefined;
    }
  });

  const likedTracks = $derived(getLikedTracks());

  function onRailPointerDown(e: PointerEvent, idx: number): void {
    const p = playlists[idx];
    if (p) {
      railSnapshot = playlists.slice();
      start(e, { idx, path: p.id });
    }
  }
</script>

<div class="rail-section">
  <div class="rail-head">
    {#if sidebarOpen}
      <span class="rail-title">{t("common.playlists")}</span>
    {/if}
    <div class="rail-actions">
      <button class="icon-btn small" onclick={onMoveToVynl} aria-label={t("common.moveToVynl")}>
        <Import size={14} stroke-width={1.5} />
      </button>
      <button
        class="icon-btn small"
        onclick={onNewPlaylist}
        aria-label={t("common.newPlaylistTitle")}
      >
        <Plus size={14} stroke-width={1.5} />
      </button>
    </div>
  </div>

  <div class="rail" role="list" oncontextmenu={onShowRailCtx} bind:this={drag.rowsEl}>
    {#if likedTracks.length > 0 || page === "catalogue:liked"}
      <button
        class="rail-item rail-liked"
        class:active={page === "catalogue:liked"}
        onclick={onOpenLikedSongs}
        aria-label={sidebarOpen ? undefined : t("catalogue.likedSongs")}
        title={sidebarOpen ? undefined : t("catalogue.likedSongs")}
      >
        <div class="rail-cover liked-cover">
          <Heart size={15} stroke-width={1.8} fill="currentColor" />
        </div>
        {#if sidebarOpen}
          <span class="rail-meta">
            <span class="rail-name">{t("catalogue.likedSongs")}</span>
            <span class="rail-desc">
              {likedTracks.length}
              {likedTracks.length === 1 ? t("library.song") : t("common.songs")}
            </span>
          </span>
        {/if}
      </button>
    {/if}

    {#each railList as p, i (p.id)}
      {@const covers = getPlaylistCovers(p.id).slice(0, 4)}
      <button
        class="rail-item"
        data-playlist={p.id}
        class:active={page === "playlist" && selectedId === p.id}
        class:dragging={drag.dragging && drag.grabIdx === i}
        class:drag-over={drag.dragging && drag.overIdx === i && drag.grabIdx !== i}
        onclick={() => {
          if (shouldSkipClick()) return;
          onOpenPlaylist(p.id);
        }}
        onpointerdown={(e) => onRailPointerDown(e, i)}
        oncontextmenu={(e) => onShowCtx(e, p.id, p.name)}
        aria-label={sidebarOpen ? undefined : p.name}
        title={sidebarOpen ? undefined : p.name}
      >
        {#if covers.length >= 4}
          <div class="rail-cover-grid">
            {#each covers.slice(0, 4) as c}
              <img
                class="rail-cover-tile"
                use:blobSrc={c}
                alt=""
                loading="lazy"
                draggable="false"
                onerror={() => markCoverFailed(c)}
              />
            {/each}
          </div>
        {:else if covers.length > 0}
          <img
            class="rail-cover"
            use:blobSrc={covers[0]}
            alt=""
            loading="lazy"
            draggable="false"
            onerror={() => markCoverFailed(covers[0])}
          />
        {:else}
          <div class="rail-cover placeholder">
            <Disc3 size={16} stroke-width={1.25} />
          </div>
        {/if}

        {#if sidebarOpen}
          <span class="rail-meta">
            <span class="rail-name">{p.name}</span>
            <span class="rail-desc">
              {p.trackCount}
              {p.trackCount === 1 ? t("library.song") : t("common.songs")}
            </span>
          </span>
        {/if}
      </button>
    {/each}

    {#if playlists.length === 0 && sidebarOpen}
      <div class="rail-empty">
        <span>{t("common.noPlaylistsYet")}</span>
      </div>
    {/if}
  </div>
</div>

<style>
  .rail-section {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .rail-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 6px 2px;
    min-height: 24px;
  }

  :global(.sidebar.collapsed) .rail-head {
    display: none;
  }

  .rail-title {
    font-size: 9.5px;
    letter-spacing: 0.18em;
    color: var(--faint);
    text-transform: uppercase;
  }

  .rail-actions {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .rail {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: none;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 0 2px;
  }

  .rail::-webkit-scrollbar {
    width: 0;
    height: 0;
  }

  .rail-item {
    position: relative;
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 4px 6px;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: inherit;
    text-align: left;
    cursor: pointer;
    flex-shrink: 0;
    transition:
      background 0.15s,
      color 0.15s;
    user-select: none;
  }

  .rail-item:hover {
    background: var(--bg-raise);
  }

  .rail-item.active {
    background: var(--bg-raise);
  }

  .rail-item.dragging {
    opacity: 0.35;
  }

  .rail-item.drag-over {
    background: transparent;
  }

  .rail-item.drag-over::before {
    content: "";
    position: absolute;
    top: -1px;
    left: 6px;
    right: 6px;
    height: 2px;
    background: var(--line-strong);
    border-radius: 1px;
  }

  .rail-cover {
    width: var(--cover);
    height: var(--cover);
    border-radius: var(--radius-sm);
    object-fit: cover;
    flex-shrink: 0;
    background: var(--bg-raise);
  }

  .rail-cover.placeholder,
  .liked-cover {
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--bg-raise);
    border: 1px solid var(--line);
    color: var(--muted);
  }

  .liked-cover {
    color: var(--accent);
  }

  .rail-cover-grid {
    width: var(--cover);
    height: var(--cover);
    flex-shrink: 0;
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 1px;
    border-radius: var(--radius-sm);
    overflow: hidden;
    background: var(--bg-raise);
  }

  .rail-cover-tile {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
    background: var(--bg-raise);
  }

  .rail-meta {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .rail-name {
    font-size: 13px;
    font-weight: 500;
    line-height: 1.25;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .rail-desc {
    font-size: 10px;
    line-height: 1.2;
    color: var(--faint);
    letter-spacing: 0.02em;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .rail-empty {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 100%;
    padding: 14px 8px;
    color: var(--faint);
    font-size: 11px;
    text-align: center;
  }

  :global(.sidebar.collapsed) .rail {
    padding: 0;
  }

  :global(.sidebar.collapsed) .rail-item {
    justify-content: center;
    width: calc(var(--collapsed-w) - 8px);
    aspect-ratio: 1;
    padding: 0;
    gap: 0;
    margin-inline: auto;
    flex-shrink: 0;
  }

  :global(.sidebar.collapsed) .rail-empty {
    display: none;
  }
</style>
