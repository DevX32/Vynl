<script lang="ts">
  import { untrack } from "svelte";
  import { LoaderCircle, ListMusic, ListPlus, X } from "lucide-svelte";
  import {
    getCurrentTrack,
    matchesCurrentSong,
    requestPlay,
    addToQueue,
  } from "@state/now-playing.svelte";
  import { getLibrary } from "@state/library.svelte";
  import { setShuffle } from "@state/player.svelte";
  import { registerCatalogueTracks } from "@state/catalogue.svelte";
  import { totalSeconds, matchesQuery } from "@lib/util/format";
  import { toasts } from "@lib/ui/notch";
  import { vynl } from "@lib/api/vynl";
  import type { CtxEntry } from "@lib/ui/context-menu";
  import {
    getCurrentPlaylist,
    isPlaylistLoading,
    markCoverFailed,
    resolvePlaylistCovers,
    tracksOf,
  } from "@state/playlists.svelte";
  import { t } from "@lib/i18n";
  import { getFailedTracks, setFailedTracks } from "@state/failed-imports.svelte";
  import type { LibraryTrack } from "@lib/api/types";
  import BulkTracksOverlay from "./BulkTracksOverlay.svelte";
  import PlaylistDetailHero from "./detail/PlaylistDetailHero.svelte";
  import PlaylistDetailTracks from "./detail/PlaylistDetailTracks.svelte";
  import PlaylistDetailDialogs from "./detail/PlaylistDetailDialogs.svelte";
  import {
    addPathsToPlaylist,
    confirmDeletePlaylistAction,
    downloadTracksToPlaylist,
    movePlaylistTrack,
    removePlaylistCoverAction,
    removePlaylistTrack,
    retryFailedTracks,
    savePlaylistCoverFromFile,
    savePlaylistRenameAction,
  } from "./detail/playlistDetailActions";

  let q = $state("");
  let ctxMenu = $state<{ x: number; y: number; idx: number } | null>(null);
  let detailTab = $state<"tracks" | "failed">("tracks");
  let retryingFailed = $state(false);
  let removeTarget = $state<LibraryTrack | null>(null);
  let removeBusy = $state(false);
  let lastPlaylistId: string | undefined;
  let adding = $state(false);
  let downloadBusy = $state(false);
  let coverBusy = $state(false);
  let editOpen = $state(false);
  let editRename = $state("");
  let editBusy = $state(false);
  let confirmDeletePlaylistOpen = $state(false);

  const pl = $derived(getCurrentPlaylist());
  const library = $derived(getLibrary());
  const playlistStreams = $derived(pl?.streams ?? []);
  const loading = $derived(isPlaylistLoading());

  $effect(() => {
    const id = pl?.id;
    if (id !== lastPlaylistId) {
      lastPlaylistId = id;
      untrack(() => {
        if (q !== "") q = "";
        detailTab = "tracks";
        adding = false;
      });
    }
    const streams = pl?.streams;
    if (streams && streams.length > 0) {
      const id = window.setTimeout(() => registerCatalogueTracks(streams), 0);
      return () => window.clearTimeout(id);
    }
  });

  const currentTracks = $derived(pl ? tracksOf(pl) : []);
  const existingPaths = $derived(new Set(currentTracks.map((track) => track.path)));
  const addableLibrary = $derived(library.filter((track) => !existingPaths.has(track.path)));
  const covers = $derived(resolvePlaylistCovers(pl?.cover, currentTracks));
  const needle = $derived(q.toLowerCase());
  const plHits = $derived(
    needle
      ? currentTracks.filter((t) =>
          matchesQuery(needle, `${t.title} ${t.artist} ${t.album}`.toLowerCase()),
        )
      : currentTracks,
  );
  const storedFailedTracks = $derived(pl ? getFailedTracks(pl.id) : []);
  const failedTracks = $derived(
    storedFailedTracks.filter(
      (failed) =>
        !library.some(
          (track) =>
            track.title.trim().toLowerCase() === failed.title.trim().toLowerCase() &&
            track.artist.trim().toLowerCase() === failed.artist.trim().toLowerCase(),
        ),
    ),
  );

  $effect(() => {
    const id = pl?.id;
    if (!id) return;
    if (storedFailedTracks.length > 0 && failedTracks.length !== storedFailedTracks.length) {
      untrack(() => setFailedTracks(id, failedTracks));
    }
  });
  const failedHits = $derived(
    needle
      ? failedTracks.filter((f) => matchesQuery(needle, `${f.title} ${f.artist}`.toLowerCase()))
      : failedTracks,
  );
  const currentTrackId = $derived(getCurrentTrack()?.id);
  const totalDur = $derived(totalSeconds(currentTracks));

  function isCurrent(track: {
    id: string;
    title: string;
    artist: string;
    duration: number;
  }): boolean {
    if (track.id === currentTrackId) return true;
    return matchesCurrentSong(track.title, track.artist, track.duration);
  }

  function playAll(shuffle = false): void {
    if (currentTracks.length === 0 || !pl) return;
    if (shuffle) setShuffle(true);
    const first = shuffle
      ? currentTracks[Math.floor(Math.random() * currentTracks.length)]
      : currentTracks[0];
    requestPlay(
      first.id,
      currentTracks.map((track) => track.path),
    );
  }

  async function addPaths(paths: string[]): Promise<void> {
    if (!pl || downloadBusy || paths.length === 0) return;
    downloadBusy = true;
    try {
      await addPathsToPlaylist({ pl, paths });
      adding = false;
    } catch (e) {
      console.warn("addToPlaylist error:", e);
      toasts.error(t("playlist.addFailed"));
    } finally {
      downloadBusy = false;
    }
  }

  async function downloadTracks(
    tracks: {
      id: string;
      title: string;
      artist: string;
      artists: { name: string; id: string | null }[];
      album: { name: string; id: string | null } | null;
      duration: number | null;
      cover: string | null;
      explicit: boolean;
    }[],
  ): Promise<void> {
    if (!pl || downloadBusy || tracks.length === 0) return;
    downloadBusy = true;
    try {
      const ok = await downloadTracksToPlaylist({ pl, tracks });
      if (ok) adding = false;
    } finally {
      downloadBusy = false;
    }
  }

  async function retryFailed(): Promise<void> {
    if (!pl || retryingFailed || failedTracks.length === 0) return;
    retryingFailed = true;
    try {
      await retryFailedTracks({
        pl,
        failedTracks,
        onDone: (unmatched) => {
          if (unmatched.length === 0) detailTab = "tracks";
        },
      });
    } catch {
      toasts.error(t("moveToVynl.importFailed"));
    } finally {
      retryingFailed = false;
    }
  }

  async function moveTrack(fromPath: string, toPath: string): Promise<void> {
    if (!pl) return;
    try {
      await movePlaylistTrack({ pl, fromPath, toPath });
    } catch (e) {
      console.warn("moveInPlaylist error:", e);
      toasts.error(t("playlist.reorderFailed"));
    }
  }

  async function confirmRemoveTrack(): Promise<void> {
    const target = removeTarget;
    if (!target || !pl || removeBusy) return;
    removeBusy = true;
    try {
      await removePlaylistTrack({ pl, target });
    } catch (e) {
      console.warn("removeFromPlaylist error:", e);
      toasts.error(t("playlist.removeTrackFailed"));
    } finally {
      removeBusy = false;
      removeTarget = null;
    }
  }

  function showTrackCtx(e: MouseEvent, idx: number): void {
    e.preventDefault();
    if (downloadBusy) return;
    ctxMenu = { x: e.clientX, y: e.clientY, idx };
  }

  function trackCtxItems(): CtxEntry[] {
    if (!ctxMenu || !pl) return [];
    const trk = plHits[ctxMenu.idx];
    if (!trk) return [];
    const items: CtxEntry[] = [
      { label: t("common.addToQueue"), icon: ListPlus, action: () => addToQueue(trk.path) },
    ];
    if (!downloadBusy) {
      items.push(
        { type: "separator" },
        {
          label: t("playlist.remove"),
          icon: X,
          danger: true,
          action: () => {
            removeTarget = trk;
          },
        },
      );
    }
    return items;
  }

  async function onCoverFile(e: Event): Promise<void> {
    const input = e.target as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file || !pl || coverBusy) return;
    coverBusy = true;
    try {
      await savePlaylistCoverFromFile({ pl, file });
    } catch (err) {
      console.warn("set playlist cover failed:", err);
      toasts.error(t("playlist.coverFailed"));
    } finally {
      coverBusy = false;
    }
  }

  function openEditModal(): void {
    if (!pl) return;
    editRename = pl.name;
    confirmDeletePlaylistOpen = false;
    editOpen = true;
  }

  async function savePlaylistRename(): Promise<void> {
    if (!pl || editBusy) return;
    editBusy = true;
    try {
      await savePlaylistRenameAction({ pl, name: editRename });
      editOpen = false;
    } catch (err) {
      console.warn("rename playlist failed:", err);
      toasts.error(t("playlist.renameFailed"));
    } finally {
      editBusy = false;
    }
  }

  async function removeCover(): Promise<void> {
    if (!pl || coverBusy) return;
    coverBusy = true;
    try {
      await removePlaylistCoverAction(pl);
    } catch (err) {
      console.warn("remove playlist cover failed:", err);
      toasts.error(t("playlist.coverFailed"));
    } finally {
      coverBusy = false;
    }
  }

  async function confirmDeletePlaylist(): Promise<void> {
    if (!pl || editBusy) return;
    editBusy = true;
    try {
      await confirmDeletePlaylistAction(pl);
      confirmDeletePlaylistOpen = false;
      editOpen = false;
    } catch (err) {
      console.warn("delete playlist failed:", err);
      toasts.error(t("playlists.deleteFailed"));
    } finally {
      editBusy = false;
    }
  }
</script>

<div class="pl-detail">
  {#if loading && !pl}
    <div class="pl-loading" role="status">
      <LoaderCircle size={18} stroke-width={1.5} class="spin" />
      <span class="mono">{t("common.loading")}</span>
    </div>
  {:else if pl}
    <PlaylistDetailHero
      {pl}
      {covers}
      trackCount={currentTracks.length}
      {totalDur}
      {q}
      {downloadBusy}
      onQueryChange={(v) => (q = v)}
      onPlay={playAll}
      onAdd={() => (adding = true)}
      onCancelDownload={() => void vynl.cancelDownload()}
      onEdit={openEditModal}
      onCoverError={markCoverFailed}
    />

    <PlaylistDetailTracks
      tracks={currentTracks}
      hits={plHits}
      {q}
      totalTrackCount={pl.paths.length}
      {detailTab}
      {failedTracks}
      {failedHits}
      {downloadBusy}
      {retryingFailed}
      {isCurrent}
      onTabChange={(tab) => (detailTab = tab)}
      onPlayTrack={(trk) =>
        requestPlay(
          trk.id,
          currentTracks.map((track) => track.path),
        )}
      onMove={(fromPath, toPath) => void moveTrack(fromPath, toPath)}
      onContextMenu={showTrackCtx}
      onRetryFailed={() => void retryFailed()}
      onClearFailed={() => {
        if (pl) setFailedTracks(pl.id, []);
        detailTab = "tracks";
      }}
    />

    {#if adding}
      <BulkTracksOverlay
        addTracks={addableLibrary}
        downloadTracks={playlistStreams}
        busy={downloadBusy}
        onClose={() => (adding = false)}
        onSubmit={(picked, mode) => {
          if (mode === "add") {
            const paths = picked
              .map((t) => (t as { path?: string }).path ?? library.find((l) => l.id === t.id)?.path)
              .filter((p): p is string => !!p);
            void addPaths(paths);
          } else {
            void downloadTracks(picked as any);
          }
        }}
      />
    {/if}
  {:else}
    <div class="tbl-empty">
      <ListMusic size={30} stroke-width={1.1} />
      <span class="display">{t("playlists.playlistUnavailable")}</span>
    </div>
  {/if}

  <PlaylistDetailDialogs
    {pl}
    {ctxMenu}
    ctxItems={trackCtxItems()}
    onCloseCtx={() => (ctxMenu = null)}
    {removeTarget}
    onConfirmRemove={() => void confirmRemoveTrack()}
    onCloseRemove={() => (removeTarget = null)}
    {editOpen}
    bind:editRename
    {editBusy}
    {coverBusy}
    {covers}
    {confirmDeletePlaylistOpen}
    onCloseEdit={() => (editOpen = false)}
    onSaveRename={() => void savePlaylistRename()}
    onDeleteFromEdit={() => {
      editOpen = false;
      confirmDeletePlaylistOpen = true;
    }}
    onRemoveCover={() => void removeCover()}
    {onCoverFile}
    onConfirmDeletePlaylist={() => void confirmDeletePlaylist()}
    onCloseDeletePlaylist={() => {
      if (!editBusy) confirmDeletePlaylistOpen = false;
    }}
  />
</div>

<style>
  .pl-detail {
    position: relative;
    height: 100%;
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-height: 0;
    --cover-size: 40px;
    --track-cols: 28px var(--cover-size, 36px) minmax(0, 1fr) minmax(0, 1fr) 44px;
  }

  .pl-loading {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    flex: 1;
    min-height: 0;
    color: var(--faint);
    font-size: 11.5px;
  }

  .pl-loading :global(.spin) {
    display: inline-flex;
    align-items: center;
    animation: spin 0.85s linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .pl-detail :global(.tbl-head) {
    grid-template-columns: var(--track-cols);
  }

  .tbl-empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    color: var(--faint);
  }

  .tbl-empty .display {
    font-size: 26px;
    color: var(--dim);
  }

  @container player (max-width: 420px) {
    .pl-detail {
      --track-cols: 20px minmax(0, 1fr) minmax(0, 1fr);
      --col-gap: 6px;
      --row-px: 8px;
      --row-py: 6px;
    }

    .pl-detail :global(.h-cover),
    .pl-detail :global(.h-dur) {
      display: none;
    }
  }
</style>
