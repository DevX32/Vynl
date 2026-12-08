<script lang="ts">
  import {
    getCurrentTrack,
    getUserQueue,
    getContextUpcoming,
    getPlayToken,
  } from "@state/now-playing.svelte";
  import { playTrack, removeQueueTrack, reorderQueueTrack } from "@lib/playback/playback.svelte";
  import { getCurrentLoop, getCurrentShuffle } from "@state/player.svelte";
  import { fmtTime } from "../../lib/util/format";
  import { useDragList } from "@lib/ui/drag-list.svelte";
  import { t } from "@lib/i18n";
  import { toasts } from "@lib/ui/notch";
  import { fade, slide } from "svelte/transition";
  import type { LibraryTrack } from "@lib/api/types";
  import ContextMenu from "../../components/ContextMenu.svelte";
  import VirtualList from "../../components/VirtualList.svelte";
  import TrackCover from "../../components/TrackCover.svelte";
  import { X, Trash2 } from "lucide-svelte";
  import { setSidePanelOpen } from "@state/side-panel.svelte";
  import { isJamGuestControl, jamGuestRequest } from "@state/listen-together.svelte";
  import { catalogueIdFromPath } from "@lib/api/catalogue";

  function rowPlay(q: LibraryTrack): void {
    if (isJamGuestControl()) {
      if (catalogueIdFromPath(q.path)) {
        jamGuestRequest({ k: "jump", vid: q.id });
      } else {
        toasts.info(t("listenAlong.localTracksNotShared"));
      }
      return;
    }
    playTrack(q.id);
  }
  import ListenAlong from "../../components/ListenAlong.svelte";

  type PanelTab = "queue" | "listen";
  let tab = $state<PanelTab>("queue");
  type QueueSection = "user" | "context";

  let queueBodyEl: HTMLDivElement | undefined = $state();
  let ctx = $state<{ x: number; y: number; path: string } | null>(null);

  const calm =
    typeof window !== "undefined" &&
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  const np = $derived(getCurrentTrack());
  const playToken = $derived(getPlayToken());
  const repeating = $derived(getCurrentLoop() === "one");
  const userQueue = $derived(getUserQueue());
  const contextUpcoming = $derived(getContextUpcoming(getCurrentShuffle(), getCurrentLoop()));
  const nextUpLabel = $derived(
    getCurrentLoop() === "all" ? t("player.nextUpRepeatAll") : t("player.nextUp"),
  );

  function tracksOf(section: string | null) {
    return section === "context" ? contextUpcoming : userQueue;
  }

  const { drag, start, shouldSkipClick } = useDragList({
    pathAt: (section, idx) => tracksOf(section)[idx]?.path,
    onReorder: (from, to) => {
      if (!isJamGuestControl()) reorderQueueTrack(from, to);
    },
  });

  function onRowPointerDown(e: PointerEvent, section: QueueSection, idx: number): void {
    if (isJamGuestControl()) return;
    const track = tracksOf(section)[idx];
    if (track)
      start(e, { section, idx, path: track.path, paths: tracksOf(section).map((t) => t.path) });
  }

  function bindQueueBody(el: HTMLDivElement) {
    drag.rowsEl = el;
    queueBodyEl = el;
    return {
      destroy() {
        if (drag.rowsEl === el) drag.rowsEl = undefined;
      },
    };
  }

  $effect(() => {
    if (!np?.id || !queueBodyEl) return;
    void playToken;
    queueBodyEl.scrollTo({ top: 0, behavior: calm ? "auto" : "smooth" });
  });
</script>

<aside class="panel" transition:slide={{ axis: "x", duration: 220 }}>
  <div class="head">
    <div class="tabs" role="tablist">
      <button
        class="tab"
        class:active={tab === "queue"}
        role="tab"
        aria-selected={tab === "queue"}
        onclick={() => (tab = "queue")}
      >
        {t("common.queue")}
      </button>
      <button
        class="tab"
        class:active={tab === "listen"}
        role="tab"
        aria-selected={tab === "listen"}
        onclick={() => (tab = "listen")}
      >
        {t("listenAlong.title")}
      </button>
    </div>
    <button
      class="icon-btn close-btn"
      aria-label={t("player.closeQueue")}
      onclick={() => setSidePanelOpen(false)}
    >
      <X size={12} stroke-width={1.6} />
    </button>
  </div>

  {#snippet qrow(q: LibraryTrack, section: QueueSection, i: number)}
    <div
      class="row"
      class:user-row={section === "user"}
      class:context-row={section === "context"}
      class:drag-over={drag.dragging && drag.overIdx === i && drag.grabIdx !== i}
      class:dragging={drag.dragging && drag.grabIdx === i}
      role="button"
      tabindex="0"
      aria-label={`${q.title} - ${"artist" in q && q.artist ? q.artist : ""}`}
      style:cursor={drag.dragging ? "grabbing" : "grab"}
      onpointerdown={(e) => onRowPointerDown(e, section, i)}
      onclick={() => {
        if (shouldSkipClick()) return;
        rowPlay(q);
      }}
      onkeydown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          rowPlay(q);
        }
      }}
      oncontextmenu={(e) => {
        e.preventDefault();
        ctx = { x: e.clientX, y: e.clientY, path: q.path };
      }}
    >
      <div class="cover"><TrackCover src={q.cover} /></div>
      <div class="meta">
        <span class="title">{q.title}</span>
        {#if "artist" in q && q.artist}<span class="artist">{q.artist}</span>{/if}
      </div>
      <span class="dur mono">{fmtTime(q.duration, "--:--")}</span>
    </div>
  {/snippet}

  {#if tab === "listen"}
    <div class="body">
      <ListenAlong />
    </div>
  {:else if np}
    <div class="np">
      {#key `${np.id}:${playToken}`}
        <div class="np-inner" in:fade={{ duration: calm ? 0 : 160 }}>
          <div class="cover"><TrackCover src={np.cover} /></div>
          <div class="meta">
            <span class="np-label mono">Now playing</span>
            <span class="title accent">{np.title}</span>
            {#if "artist" in np && np.artist}<span class="artist">{np.artist}</span>{/if}
          </div>
          <span class="dur mono">{fmtTime(np.duration, "--:--")}</span>
        </div>
      {/key}
    </div>

    <div class="body" use:bindQueueBody>
      {#if !repeating && userQueue.length > 0}
        <div class="section">
          <div class="section-head">
            <span class="section-label mono">Next in queue</span>
            <span class="section-count mono">{userQueue.length}</span>
          </div>
          {#snippet userRow(q: LibraryTrack, i: number)}{@render qrow(q, "user", i)}{/snippet}
          <VirtualList
            items={userQueue}
            row={userRow}
            scrollEl={queueBodyEl ?? null}
            rowKey={(q) => q.path}
            estimateRowHeight={52}
            rowGap={2}
            smooth
          />
        </div>
      {/if}

      {#if contextUpcoming.length > 0}
        <div class="section">
          <div class="section-head">
            <span class="section-label mono">{nextUpLabel}</span>
            <span class="section-count mono">{contextUpcoming.length}</span>
          </div>
          {#snippet contextRow(q: LibraryTrack, i: number)}{@render qrow(q, "context", i)}{/snippet}
          <VirtualList
            items={contextUpcoming}
            row={contextRow}
            scrollEl={queueBodyEl ?? null}
            rowKey={(q) => q.path}
            estimateRowHeight={52}
            rowGap={2}
            smooth
          />
        </div>
      {/if}

      {#if userQueue.length === 0 && contextUpcoming.length === 0}
        <div class="empty">
          <span>{repeating ? t("player.repeating") : t("player.nothingQueued")}</span>
        </div>
      {/if}
    </div>
  {:else}
    <div class="body">
      <div class="empty">
        <span>{t("player.nothingPlaying")}</span>
        <span class="empty-sub">{t("player.pickFromLibrary")}</span>
      </div>
    </div>
  {/if}

  {#if ctx}
    <ContextMenu
      x={ctx.x}
      y={ctx.y}
      onClose={() => (ctx = null)}
      items={[
        {
          label: t("player.removeFromQueue"),
          icon: Trash2,
          danger: true,
          disabled: isJamGuestControl(),
          action: () => {
            if (!isJamGuestControl()) removeQueueTrack(ctx!.path);
          },
        },
      ]}
    />
  {/if}
</aside>

<style>
  .panel {
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    z-index: 5;
    width: 340px;
    padding: 16px;
    min-height: 0;
    background: var(--surface);
    border-left: 1px solid var(--line);
    box-shadow: var(--shadow-lg);
    overflow: hidden;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }

  .tabs {
    flex: 1;
    display: flex;
    gap: 4px;
    padding: 4px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--line);
    background: var(--bg-raise);
  }
  .tab {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    height: 28px;
    border: none;
    border-radius: calc(var(--radius-sm) - 2px);
    background: transparent;
    color: var(--faint);
    font-size: 11px;
    letter-spacing: 0.02em;
    cursor: pointer;
    transition:
      background 0.12s,
      color 0.12s;
  }
  .tab:hover {
    color: var(--dim);
  }
  .tab.active {
    background: var(--surface);
    color: var(--text);
    box-shadow: var(--shadow-sm);
  }

  .close-btn:hover {
    background: var(--surface);
    border-color: var(--line-strong);
  }

  .np {
    padding: 8px;
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
    background: var(--bg-raise);
  }
  .np-inner {
    display: grid;
    grid-template-columns: 40px 1fr 42px;
    align-items: center;
    gap: 10px;
  }
  .np-label {
    font-size: 9px;
    letter-spacing: 0.12em;
    text-transform: uppercase;
    color: var(--faint);
  }

  .body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: none;
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding-right: 2px;
  }
  .body::-webkit-scrollbar {
    display: none;
  }

  .section {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .section-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 2px 6px 2px 4px;
  }
  .section-label {
    font-size: 9px;
    color: var(--faint);
    letter-spacing: 0.14em;
    text-transform: uppercase;
  }
  .section-count {
    position: relative;
    z-index: 0;
    width: 22px;
    height: 22px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 9.5px;
    color: var(--dim);
    line-height: 1;
    letter-spacing: 0.04em;
    flex-shrink: 0;
    margin: 3px;
  }
  .section-count::before {
    content: "";
    position: absolute;
    inset: 0;
    z-index: -1;
    transform: rotate(45deg);
    background: var(--bg-raise);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
  }

  .row {
    display: grid;
    grid-template-columns: 40px 1fr 42px;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 6px 8px;
    border-radius: var(--radius-sm);
    text-align: left;
    transition: background 0.12s;
    border: none;
    background: transparent;
    user-select: none;
  }
  .row:hover {
    background: var(--bg-raise);
  }
  .row.dragging {
    opacity: 0.3;
  }
  .row.drag-over {
    background: transparent;
  }

  .cover {
    display: flex;
    --cover-size: 40px;
  }
  .meta {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .title {
    font-size: 12px;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    line-height: 1.25;
  }
  .title.accent {
    color: var(--accent);
  }
  .artist {
    font-size: 10.5px;
    color: var(--dim);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .dur {
    font-size: 11px;
    color: var(--faint);
    text-align: right;
    font-variant-numeric: tabular-nums;
  }

  .empty {
    flex: 1;
    min-height: 120px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    text-align: center;
    color: var(--faint);
    font-size: 12px;
  }
  .empty-sub {
    font-size: 10px;
    opacity: 0.7;
  }

  @container player (max-width: 560px) {
    .panel {
      display: none;
    }
  }
</style>
