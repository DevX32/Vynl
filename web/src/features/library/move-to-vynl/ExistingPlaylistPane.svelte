<script lang="ts">
  import { Search, ListMusic, Check } from "lucide-svelte";
  import { t } from "@lib/i18n";
  import { norm } from "./model";

  type Playlist = { id: string; name: string; trackCount: number };

  let {
    playlists,
    suggestedName,
    busy,
    query = $bindable(""),
    onPick,
  }: {
    playlists: Playlist[];
    suggestedName: string;
    busy: boolean;
    query: string;
    onPick: (playlistId: string) => void;
  } = $props();

  const existingMatch = $derived(
    suggestedName ? playlists.find((p) => norm(p.name) === norm(suggestedName)) : undefined,
  );

  const filtered = $derived.by(() => {
    const q = norm(query);
    const list = q ? playlists.filter((p) => norm(p.name).includes(q)) : [...playlists];
    if (!existingMatch) return list;
    return [
      ...list.filter((p) => p.id === existingMatch.id),
      ...list.filter((p) => p.id !== existingMatch.id),
    ];
  });
</script>

<div class="pane">
  <div class="search">
    <Search size={13} stroke-width={1.5} />
    <input
      class="search-input"
      type="text"
      placeholder={t("moveToVynl.filter")}
      bind:value={query}
      spellcheck={false}
      autocomplete="off"
      autocapitalize="off"
    />
  </div>
  <div class="list">
    {#each filtered as pl (pl.id)}
      <button
        class="item"
        class:match={existingMatch?.id === pl.id}
        disabled={busy}
        onclick={() => onPick(pl.id)}
      >
        <span class="item-icon">
          {#if existingMatch?.id === pl.id}
            <Check size={13} stroke-width={2} />
          {:else}
            <ListMusic size={13} />
          {/if}
        </span>
        <span class="item-name">{pl.name}</span>
        {#if existingMatch?.id === pl.id}
          <span class="tag mono">{t("common.sameName")}</span>
        {/if}
        <span class="count mono">{pl.trackCount}</span>
      </button>
    {:else}
      <div class="empty mono">
        {query.trim() ? t("common.noPlaylistMatches") : t("common.noPlaylistsYet")}
      </div>
    {/each}
  </div>
</div>

<style>
  .pane {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px 16px 16px;
    min-height: 0;
  }

  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 9px 12px;
    border-radius: var(--radius-sm);
    background: var(--bg);
    border: 1px solid var(--line-strong);
    color: var(--faint);
    flex-shrink: 0;
    transition:
      border-color 0.15s,
      background 0.15s;
  }

  .search-input {
    flex: 1;
    min-width: 0;
    background: none;
    border: none;
    outline: none;
    font-size: 12px;
    color: var(--text);
  }

  .search-input::placeholder {
    color: var(--faint);
  }

  .list {
    max-height: 190px;
    min-height: 70px;
    overflow-y: auto;
    scrollbar-width: none;
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
  }

  .list::-webkit-scrollbar {
    width: 0;
  }

  .item {
    display: flex;
    align-items: center;
    gap: 9px;
    width: 100%;
    padding: 9px 12px;
    background: none;
    border: none;
    border-bottom: 1px solid var(--line);
    color: var(--text);
    cursor: pointer;
    text-align: left;
    transition: background 0.1s;
  }

  .item:last-child {
    border-bottom: none;
  }

  .item:hover:not(:disabled) {
    background: var(--bg-raise);
  }

  .item:disabled {
    opacity: 0.4;
    cursor: default;
  }

  .item-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--faint);
    flex-shrink: 0;
  }

  .item.match .item-icon {
    color: var(--accent);
  }

  .item-name {
    flex: 1;
    min-width: 0;
    font-size: 12.5px;
    font-weight: 500;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .tag {
    flex-shrink: 0;
    font-size: 9px;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--accent);
    background: var(--accent-soft);
    border: 1px solid color-mix(in srgb, var(--accent) 35%, transparent);
    border-radius: var(--radius-sm);
    padding: 1px 6px;
  }

  .count {
    flex-shrink: 0;
    font-size: 11px;
    color: var(--faint);
    font-variant-numeric: tabular-nums;
  }

  .empty {
    padding: 20px 12px;
    text-align: center;
    font-size: 11px;
    color: var(--faint);
  }
</style>
