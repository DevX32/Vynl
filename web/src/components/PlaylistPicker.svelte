<script lang="ts">
  import { untrack } from "svelte";
  import { Search, ListMusic, Check } from "lucide-svelte";
  import { t } from "@lib/i18n";
  import { focusTrap } from "@lib/actions/focus-trap";
  import Button from "@components/Button.svelte";
  import SegmentedTabs from "@components/SegmentedTabs.svelte";

  type Playlist = { id: string; name: string; trackCount: number };

  let {
    suggestedName = "",
    trackCount = 0,
    playlists = [],
    busy = false,
    onAddExisting,
    onCreate,
    onSkip,
  }: {
    suggestedName?: string;
    trackCount?: number;
    playlists: Playlist[];
    busy?: boolean;
    onAddExisting: (playlistId: string) => void;
    onCreate: (name: string) => void;
    onSkip: () => void;
  } = $props();

  let query = $state("");
  let newName = $state(untrack(() => suggestedName));
  let tab = $state<"existing" | "new">(untrack(() => (playlists.length > 0 ? "existing" : "new")));
  let nameEl = $state<HTMLInputElement>();

  $effect(() => {
    if (tab === "new") nameEl?.focus();
  });

  const norm = (s: string): string => s.trim().toLowerCase();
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

  const canCreate = $derived(newName.trim().length > 0);

  function submitCreate(): void {
    if (!canCreate || busy) return;
    onCreate(newName.trim());
  }

  function handleKey(e: KeyboardEvent): void {
    if (e.key === "Escape" && !e.defaultPrevented) {
      e.preventDefault();
      if (!busy) onSkip();
    }
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<div
  class="overlay"
  role="presentation"
  onclick={() => {
    if (!busy) onSkip();
  }}
>
  <div
    class="dialog"
    onclick={(e) => e.stopPropagation()}
    onkeydown={handleKey}
    role="dialog"
    aria-modal="true"
    aria-label={t("common.addToPlaylist")}
    tabindex="-1"
    use:focusTrap
  >
    <header class="head">
      <div class="head-text">
        <span class="title">{t("common.addToPlaylist")}</span>
        <span class="sub mono">
          {trackCount}
          {trackCount === 1 ? t("common.trackLc") : t("common.tracks")}
          {#if suggestedName}
            · {suggestedName}{/if}
        </span>
      </div>
    </header>

    <SegmentedTabs
      class="picker-tabs"
      ariaLabel={t("common.addToPlaylist")}
      value={tab}
      tabs={[{ value: "existing", label: t("moveToVynl.existingPlaylist") }, { value: "new", label: t("common.newPlaylist") }]}
      onchange={(v) => (tab = v as "existing" | "new")}
    />

    {#if tab === "existing"}
      <div class="pane">
        {#if playlists.length > 1}
          <div class="search">
            <Search size={13} stroke-width={1.5} />
            <input
              class="search-input"
              placeholder={t("playlistPicker.filter")}
              bind:value={query}
              spellcheck={false}
            />
          </div>
        {/if}

        <div class="list">
          {#each filtered as pl (pl.id)}
            <button
              class="item"
              class:match={existingMatch?.id === pl.id}
              disabled={busy}
              onclick={() => onAddExisting(pl.id)}
            >
              <span class="item-icon">
                {#if existingMatch?.id === pl.id}
                  <Check size={13} />
                {:else}
                  <ListMusic size={13} />
                {/if}
              </span>
              <span class="name">{pl.name}</span>
              {#if existingMatch?.id === pl.id}
                <span class="tag mono">{t("common.sameName")}</span>
              {/if}
              <span class="count mono">{pl.trackCount}</span>
            </button>
          {:else}
            <div class="empty mono">
              {query ? t("common.noPlaylistMatches") : t("common.noPlaylistsYet")}
            </div>
          {/each}
        </div>
      </div>
    {:else}
      <div class="pane new-pane">
        <label class="field-label mono" for="playlist-picker-name">
          {t("common.playlistName")}
        </label>
        <input
          id="playlist-picker-name"
          class="name-input"
          bind:this={nameEl}
          bind:value={newName}
          placeholder={t("common.playlistName")}
          spellcheck={false}
          onkeydown={(e) => {
            if (e.key === "Enter") submitCreate();
          }}
        />
        <Button variant="primary" class="wide" disabled={!canCreate || busy} onclick={submitCreate}>
          <span>{t("common.create")}</span>
        </Button>
      </div>
    {/if}

    <footer class="foot">
      <Button variant="ghost" disabled={busy} onclick={onSkip}>
        {t("common.cancel")}
      </Button>
    </footer>
  </div>
</div>

<style>
  .overlay {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.6);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 100;
    backdrop-filter: blur(var(--overlay-blur));
  }

  .dialog {
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
    width: 380px;
    max-height: 480px;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    box-shadow: 0 20px 60px rgba(0, 0, 0, 0.5);
    outline: none;
  }

  .head {
    padding: 16px 18px 12px;
    border-bottom: 1px solid var(--line);
  }

  .head-text {
    min-width: 0;
  }

  .title {
    display: block;
    font-size: 15px;
    font-weight: 600;
  }

  .sub {
    display: block;
    font-size: 11px;
    color: var(--dim);
    margin-top: 3px;
    letter-spacing: 0.04em;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .dialog :global(.picker-tabs) {
    margin: 10px 16px 0;
  }

  .pane {
    display: flex;
    flex-direction: column;
    min-height: 0;
    flex: 1;
  }

  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 10px 16px 0;
    padding: 0 10px;
    height: 34px;
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
    background: var(--bg-raise);
    color: var(--faint);
    flex-shrink: 0;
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
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: none;
    margin-top: 10px;
  }

  .list::-webkit-scrollbar {
    width: 0;
  }

  .item {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 9px 18px;
    background: none;
    border: none;
    border-bottom: 1px solid var(--line);
    color: var(--text);
    cursor: pointer;
    text-align: left;
    transition: background 0.1s;
  }

  .item:hover:not(:disabled) {
    background: var(--bg-raise);
  }

  .item:disabled {
    opacity: 0.4;
    cursor: default;
  }

  .item-icon {
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    color: var(--faint);
  }

  .item.match .item-icon {
    color: var(--accent);
  }

  .name {
    flex: 1;
    min-width: 0;
    font-size: 13px;
    font-weight: 500;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .tag {
    flex-shrink: 0;
    font-size: 9.5px;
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
    padding: 22px 18px;
    text-align: center;
    font-size: 11.5px;
    color: var(--faint);
  }

  .new-pane {
    padding: 14px 16px 16px;
    gap: 10px;
  }

  .field-label {
    font-size: 10.5px;
    color: var(--faint);
    letter-spacing: 0.04em;
  }

  .name-input {
    width: 100%;
    min-width: 0;
    height: 34px;
    padding: 0 10px;
    border-radius: var(--radius-sm);
    background: var(--bg-raise);
    border: 1px solid var(--line-strong);
    outline: none;
    font-size: 12px;
    color: var(--text);
  }

  .new-pane :global(.wide) {
    width: 100%;
  }

  .foot {
    padding: 10px 18px;
    border-top: 1px solid var(--line);
    display: flex;
    gap: 8px;
    align-items: center;
    justify-content: flex-end;
  }
</style>
