<script lang="ts">
  import { Plus, Check, X, Download, LoaderCircle } from "lucide-svelte";
  import { untrack } from "svelte";
  import { fade, fly } from "svelte/transition";
  import { cubicIn, cubicOut } from "svelte/easing";
  import { t } from "@lib/i18n";
  import { focusTrap } from "@lib/actions/focus-trap";
  import { stripAlbumSuffix } from "@lib/util/format";
  import SearchInput from "@components/SearchInput.svelte";
  import TrackCover from "@components/TrackCover.svelte";
  import Button from "@components/Button.svelte";
  import SegmentedTabs from "@components/SegmentedTabs.svelte";

  type Track = {
    id: string;
    title: string;
    artist: string;
    album?: string | { name?: string | null } | null;
    cover?: string | null;
  };

  let {
    addTracks = [],
    downloadTracks = [],
    busy = false,
    onClose,
    onSubmit,
    title = t("catalogue.bulkActions"),
    addLabel = t("common.addToPlaylist"),
    downloadLabel = t("catalogue.downloadToPlaylist"),
    searchPlaceholder = t("playlist.searchPlaceholder"),
    emptyText = t("catalogue.noResults"),
  }: {
    addTracks?: readonly Track[];
    downloadTracks?: readonly Track[];
    busy?: boolean;
    onClose: () => void;
    onSubmit: (picked: any[], mode: "add" | "download") => void;
    title?: string;
    addLabel?: string;
    downloadLabel?: string;
    searchPlaceholder?: string;
    emptyText?: string;
  } = $props();

  let mode = $state<"add" | "download">("add");

  let query = $state("");
  let selectedAdd = $state<Set<string>>(new Set());
  let selectedDownload = $state<Set<string>>(new Set());
  const selected = $derived(mode === "add" ? selectedAdd : selectedDownload);
  let searchInput: SearchInput | undefined = $state();

  let debouncedQuery = $state(untrack(() => query));
  let debounceTimer: ReturnType<typeof setTimeout> | undefined;

  $effect(() => {
    const value = query;
    clearTimeout(debounceTimer);
    debounceTimer = setTimeout(() => {
      debouncedQuery = value;
      debounceTimer = undefined;
    }, 150);
    return () => clearTimeout(debounceTimer);
  });

  $effect(() => {
    requestAnimationFrame(() => searchInput?.focus());
  });

  const titleCollator = new Intl.Collator();

  const tracks = $derived(mode === "add" ? addTracks : downloadTracks);

  const hits = $derived.by(() => {
    const needle = debouncedQuery.trim().toLowerCase();
    const list = needle
      ? tracks.filter((track) =>
          `${track.title} ${track.artist} ${
            typeof track.album === "string" ? track.album : (track.album?.name ?? "")
          }`
            .toLowerCase()
            .includes(needle),
        )
      : tracks;
    return [...list].sort((a, b) => titleCollator.compare(a.title, b.title));
  });

  const selectedCount = $derived(selected.size);
  const allShownSelected = $derived(
    hits.length > 0 && hits.every((track) => selected.has(track.id)),
  );

  function setSelected(next: Set<string>): void {
    if (mode === "add") selectedAdd = next;
    else selectedDownload = next;
  }

  function toggle(id: string): void {
    if (busy) return;
    const next = new Set(selected);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    setSelected(next);
  }

  function toggleAllShown(): void {
    if (busy) return;
    if (allShownSelected) {
      setSelected(new Set());
      return;
    }
    const next = new Set(selected);
    for (const track of hits) next.add(track.id);
    setSelected(next);
  }

  function albumName(track: Track): string | null {
    return typeof track.album === "string" ? track.album : (track.album?.name ?? null);
  }

  function submit(): void {
    if (busy) return;
    const picked = tracks.filter((track) => selected.has(track.id));
    if (picked.length === 0) return;
    onSubmit(picked, mode);
  }
</script>

<div
  class="dl-overlay"
  role="dialog"
  aria-modal="true"
  tabindex="-1"
  aria-label={title}
  transition:fade={{ duration: 150 }}
  onkeydown={(e) => {
    if (e.key === "Escape") onClose();
  }}
  onclick={(e) => {
    if (e.target === e.currentTarget) onClose();
  }}
>
  <div
    class="dl-panel"
    in:fly={{ x: 28, duration: 220, easing: cubicOut }}
    out:fly={{ x: 28, duration: 160, easing: cubicIn }}
    use:focusTrap
  >
    <div class="dl-head">
      <span class="title display">{title}</span>
      <button class="icon-btn close-btn" onclick={onClose} aria-label={t("common.close")}>
        <X size={12} stroke-width={1.6} />
      </button>
    </div>

    <div class="dl-content">
      <SegmentedTabs
        class="dl-tabs"
        ariaLabel={title}
        disabled={busy}
        value={mode}
        tabs={[
          { value: "add", label: addLabel },
          { value: "download", label: downloadLabel },
        ]}
        onchange={(v) => (mode = v as "add" | "download")}
      />

      <div class="dl-search">
        <SearchInput
          bind:this={searchInput}
          value={query}
          placeholder={searchPlaceholder}
          oninput={(v) => (query = v)}
        />
      </div>

      <div class="dl-tools">
        <button class="tool-btn" disabled={busy} onclick={toggleAllShown}>
          {allShownSelected ? t("common.clear") : t("catalogue.selectAll")}
        </button>
        <span class="tool-count mono">
          {t("catalogue.selected", { n: selectedCount })}
        </span>
      </div>

      <div class="dl-body">
        {#if hits.length === 0}
          <div class="dl-empty mono">
            <span>{emptyText}</span>
          </div>
        {:else}
          {#each hits as track (track.id)}
            {@const isSelected = selected.has(track.id)}
            <div class="dl-row" class:on={isSelected}>
              <TrackCover src={track.cover ?? null} shadow="var(--shadow-sm)" />
              <button class="dl-row-main" disabled={busy} onclick={() => toggle(track.id)}>
                <span class="dl-row-title display">
                  {stripAlbumSuffix(track.title, albumName(track))}
                </span>
                <span class="dl-row-artist mono">{track.artist}</span>
              </button>
              <button
                class="icon-btn mini"
                class:added={isSelected}
                disabled={busy}
                onclick={() => toggle(track.id)}
                aria-label={isSelected ? t("common.close") : t("playlist.add")}
              >
                {#if isSelected}
                  <Check size={12} stroke-width={1.5} />
                {:else}
                  <Plus size={12} stroke-width={1.5} />
                {/if}
              </button>
            </div>
          {/each}
        {/if}
      </div>

      <div class="dl-foot">
        <Button
          variant="primary"
          disabled={selectedCount === 0 || busy}
          onclick={submit}
          class="dl-action"
        >
          {#if busy}
            <span class="spin">
              <LoaderCircle size={13} stroke-width={1.5} />
            </span>
          {:else if mode === "add"}
            <Plus size={13} stroke-width={1.5} />
          {:else}
            <Download size={13} stroke-width={1.5} />
          {/if}
          {mode === "add"
            ? t("catalogue.addN", { n: selectedCount })
            : t("catalogue.downloadN", { n: selectedCount })}
        </Button>
      </div>
    </div>
  </div>
</div>

<style>
  .dl-overlay {
    position: absolute;
    top: 0;
    bottom: 0;
    left: 0;
    right: -32px;
    display: flex;
    justify-content: flex-end;
    z-index: var(--z-overlay-low);
  }

  .dl-panel {
    width: 380px;
    max-width: 90%;
    height: 100%;
    background: var(--surface);
    border-left: 1px solid var(--line-strong);
    display: flex;
    flex-direction: column;
  }

  .dl-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 14px 18px;
    border-bottom: 1px solid var(--line);
    flex-shrink: 0;
  }

  .title {
    font-size: 16px;
    font-weight: 600;
  }

  .dl-content {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    padding: 16px 18px;
  }

  .dl-panel :global(.dl-tabs) {
    margin-bottom: 10px;
  }

  .dl-search {
    flex-shrink: 0;
    margin-bottom: 10px;
  }

  .dl-tools {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    margin-bottom: 8px;
    padding: 0 2px;
  }

  .tool-btn {
    font-size: 10px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--faint);
    cursor: pointer;
    padding: 0;
    border: none;
    background: none;
    transition: color 0.12s;
  }

  .tool-btn:hover {
    color: var(--text);
    text-decoration: underline;
    text-underline-offset: 2px;
  }

  .tool-count {
    font-size: 11.5px;
    color: var(--dim);
    letter-spacing: 0.02em;
  }

  .dl-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding-bottom: 8px;
  }

  .dl-empty {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 30px 0;
    color: var(--faint);
    font-size: 11.5px;
  }

  .dl-empty :global(svg) {
    flex-shrink: 0;
  }

  .dl-row {
    --cover-size: 36px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 5px 6px;
    border-radius: var(--radius-sm);
    transition: background 0.12s;
  }

  .dl-row:hover {
    background: var(--bg-raise);
  }

  .dl-row.on {
    background: var(--accent-soft);
  }

  .dl-row-main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 1px;
    background: none;
    border: none;
    padding: 0;
    text-align: left;
    cursor: pointer;
  }

  .dl-row-main:disabled {
    cursor: default;
    opacity: 0.7;
  }

  .dl-row-title {
    width: 100%;
    font-size: 11.5px;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .dl-row-artist {
    width: 100%;
    font-size: 10px;
    color: var(--dim);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .icon-btn.mini {
    width: 22px;
    height: 22px;
    border-radius: var(--radius-sm);
    background: none;
    border: none;
    color: var(--faint);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 0;
    cursor: pointer;
    transition:
      color 0.15s,
      background 0.15s;
  }

  .icon-btn.mini:hover {
    color: var(--text);
    background: var(--bg-raise);
  }

  .icon-btn.mini.added {
    color: var(--green);
  }

  .dl-foot {
    flex-shrink: 0;
    display: flex;
    gap: 8px;
    padding-top: 12px;
    border-top: 1px solid var(--line);
  }

  .dl-foot :global(.dl-action) {
    flex: 1;
  }
</style>
