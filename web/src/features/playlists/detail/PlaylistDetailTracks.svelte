<script lang="ts">
  import { ListMusic, LoaderCircle } from "lucide-svelte";
  import { fmtTime } from "@lib/util/format";
  import { useDragList } from "@lib/ui/drag-list.svelte";
  import SegmentedTabs from "@components/SegmentedTabs.svelte";
  import TrackCover from "@components/TrackCover.svelte";
  import EqualizerBars from "@components/EqualizerBars.svelte";
  import VirtualList from "@components/VirtualList.svelte";
  import TrackTableHead from "@components/TrackTableHead.svelte";
  import { t } from "@lib/i18n";
  import type { LibraryTrack } from "@lib/api/types";

  type FailedTrack = { title: string; artist: string };

  type Props = {
    tracks: LibraryTrack[];
    hits: LibraryTrack[];
    q: string;
    totalTrackCount: number;
    detailTab: "tracks" | "failed";
    failedTracks: FailedTrack[];
    failedHits: FailedTrack[];
    downloadBusy: boolean;
    retryingFailed: boolean;
    isCurrent: (track: LibraryTrack) => boolean;
    onTabChange: (tab: "tracks" | "failed") => void;
    onPlayTrack: (track: LibraryTrack) => void;
    onMove: (fromPath: string, toPath: string) => void;
    onContextMenu: (e: MouseEvent, idx: number) => void;
    onRetryFailed: () => void;
    onClearFailed: () => void;
  };

  let {
    tracks,
    hits,
    q,
    totalTrackCount,
    detailTab,
    failedTracks,
    failedHits,
    downloadBusy,
    retryingFailed,
    isCurrent,
    onTabChange,
    onPlayTrack,
    onMove,
    onContextMenu,
    onRetryFailed,
    onClearFailed,
  }: Props = $props();

  const { drag, start, shouldSkipClick } = useDragList({
    pathAt: (_section, idx) => hits[idx]?.path,
    onReorder: (fromPath, toPath) => void onMove(fromPath, toPath),
  });

  let tracksEl: HTMLDivElement | undefined = $state();

  function onRowPointerDown(e: PointerEvent, idx: number): void {
    if (downloadBusy || !!q) return;
    const track = hits[idx];
    if (track) {
      start(e, { idx, path: track.path, paths: hits.map((t) => t.path) });
    }
  }

  function bindTrackRows(el: HTMLDivElement) {
    drag.rowsEl = el;
    tracksEl = el;
    return {
      destroy() {
        if (drag.rowsEl === el) drag.rowsEl = undefined;
      },
    };
  }
</script>

{#if failedTracks.length > 0}
  <SegmentedTabs
    class="detail-tabs"
    value={detailTab}
    stretch={false}
    tabs={[
      { value: "tracks", label: `${t("common.tracks")} (${tracks.length})` },
      { value: "failed", label: `${t("common.failed")} (${failedTracks.length})` },
    ]}
    onchange={(v) => onTabChange(v as "tracks" | "failed")}
  />
{/if}

{#if detailTab !== "failed" || failedTracks.length === 0}
  <TrackTableHead />

  <div class="tracks" use:bindTrackRows>
    {#if hits.length === 0}
      <div class="tbl-empty">
        <ListMusic size={30} stroke-width={1.1} />
        <span class="display">
          {totalTrackCount === 0 ? t("playlist.empty") : t("common.noMatches")}
        </span>
        <span class="mono sub">
          {totalTrackCount === 0
            ? t("playlist.addSomeTracks")
            : t("common.nothingMatchesQuery", { query: q })}
        </span>
      </div>
    {:else}
      {#snippet row(trk: LibraryTrack, i: number)}
        <div
          class="row"
          class:playing={isCurrent(trk)}
          class:drag-over={drag.dragging && drag.overIdx === i && drag.grabIdx !== i}
          class:dragging={drag.dragging && drag.grabIdx === i}
          role="button"
          tabindex="0"
          aria-label={`${trk.title} - ${trk.artist}`}
          style:cursor={!q ? (drag.dragging ? "grabbing" : "grab") : "pointer"}
          onpointerdown={(e) => onRowPointerDown(e, i)}
          oncontextmenu={(e) => onContextMenu(e, i)}
          onclick={() => {
            if (shouldSkipClick()) return;
            onPlayTrack(trk);
          }}
          onkeydown={(e) => {
            if (e.key === "Enter" || e.key === " ") {
              e.preventDefault();
              onPlayTrack(trk);
            }
          }}
        >
          <span class="c-num mono">
            {#if isCurrent(trk)}
              <EqualizerBars />
            {:else}
              {String(i + 1).padStart(2, "0")}
            {/if}
          </span>
          <div class="c-cover">
            <TrackCover src={trk.cover} shadow="var(--shadow-sm)" />
          </div>
          <div class="c-title-col">
            <span class="c-title" class:accent={isCurrent(trk)}>
              {trk.title}
            </span>
            {#if trk.album}
              <span class="c-album">{trk.album}</span>
            {/if}
          </div>
          <span class="c-artist">{trk.artist}</span>
          <span class="c-dur mono">{fmtTime(trk.duration, "--:--")}</span>
        </div>
      {/snippet}

      <VirtualList
        items={hits}
        {row}
        scrollEl={tracksEl ?? null}
        rowKey={(trk) => trk.id}
        estimateRowHeight={54}
      />
    {/if}
  </div>
{:else}
  <div class="tracks">
    {#if failedHits.length === 0}
      <div class="tbl-empty">
        <ListMusic size={30} stroke-width={1.1} />
        <span class="display">{t("common.noMatches")}</span>
      </div>
    {:else}
      {#each failedHits as f}
        <div class="failed-item">
          <span class="failed-title">{f.title}</span>
          <span class="failed-artist mono">{f.artist}</span>
        </div>
      {/each}
    {/if}
    <div class="failed-actions">
      <button class="action-btn-sm" onclick={onRetryFailed} disabled={retryingFailed}>
        {#if retryingFailed}
          <LoaderCircle size={13} stroke-width={2} class="spin" />
        {/if}
        {t("moveToVynl.retryUnmatched")}
      </button>
      <button class="action-btn-sm" onclick={onClearFailed} disabled={retryingFailed}>
        {t("common.clear")}
      </button>
    </div>
  </div>
{/if}

<style>
  .tracks {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    padding-right: 2px;
    padding-bottom: 8px;
  }

  .c-num {
    font-size: 11px;
    color: var(--faint);
    text-align: right;
    font-variant-numeric: tabular-nums;
  }

  .c-cover {
    display: flex;
  }

  .c-title-col {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }

  .c-title {
    font-size: 13px;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    line-height: 1.2;
  }

  .c-title.accent {
    color: var(--accent);
  }

  .c-album {
    font-size: 10.5px;
    color: var(--faint);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .c-artist {
    font-size: 12px;
    color: var(--dim);
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .c-dur {
    font-size: 11px;
    color: var(--faint);
    text-align: right;
    font-variant-numeric: tabular-nums;
  }

  .row {
    position: relative;
    display: grid;
    grid-template-columns: var(--track-cols);
    align-items: center;
    gap: var(--col-gap, 12px);
    padding: var(--row-py, 7px) var(--row-px, 10px);
    border-radius: var(--radius-sm);
    transition: background 0.12s;
    user-select: none;
    cursor: pointer;
  }

  .row:hover {
    background: var(--bg-raise);
  }

  .row.playing {
    background: var(--bg-raise);
  }

  .row.dragging {
    opacity: 0.3;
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

  .tbl-empty .sub {
    font-size: 10.5px;
    letter-spacing: 0.06em;
  }

  :global(.detail-tabs) {
    margin: 2px 20px 10px;
    width: fit-content;
    max-width: calc(100% - 40px);
  }

  .failed-item {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 12px;
    align-items: center;
    padding: 10px 20px;
    border-bottom: 1px solid var(--line);
  }

  .failed-title {
    font-size: 13px;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .failed-artist {
    font-size: 11.5px;
    color: var(--dim);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .failed-actions {
    display: flex;
    gap: 8px;
    padding: 14px 20px;
  }

  @container player (max-width: 420px) {
    .c-cover,
    .c-dur {
      display: none;
    }
  }
</style>
