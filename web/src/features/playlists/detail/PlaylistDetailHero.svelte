<script lang="ts">
  import { Play, Shuffle, Plus, X, Disc3, Pencil } from "lucide-svelte";
  import { fmtTotalDuration } from "@lib/util/format";
  import { blobSrc } from "@lib/util/format";
  import SearchInput from "@components/SearchInput.svelte";
  import { t } from "@lib/i18n";
  import type { Playlist } from "@lib/api/types";

  type Props = {
    pl: Playlist;
    covers: string[];
    trackCount: number;
    totalDur: number;
    q: string;
    downloadBusy: boolean;
    onQueryChange: (v: string) => void;
    onPlay: (shuffle: boolean) => void;
    onAdd: () => void;
    onCancelDownload: () => void;
    onEdit: () => void;
    onCoverError: (url: string) => void;
  };

  let {
    pl,
    covers,
    trackCount,
    totalDur,
    q,
    downloadBusy,
    onQueryChange,
    onPlay,
    onAdd,
    onCancelDownload,
    onEdit,
    onCoverError,
  }: Props = $props();
</script>

<div class="hero">
  <div class="hero-cover-wrap">
    {#if covers.length >= 2}
      <div class="hero-cover-grid">
        {#each covers as c (c)}
          <img
            class="hero-cover-tile"
            use:blobSrc={c}
            alt=""
            loading="lazy"
            draggable="false"
            onerror={() => onCoverError(c)}
          />
        {/each}
        {#each Array(4 - covers.length) as _}
          <div class="hero-cover-tile hero-cover-tile-empty"></div>
        {/each}
      </div>
    {:else if covers.length === 1}
      <img
        class="hero-cover"
        use:blobSrc={covers[0]}
        alt=""
        loading="lazy"
        draggable="false"
        onerror={() => onCoverError(covers[0])}
      />
    {:else}
      <div class="hero-cover placeholder">
        <Disc3 size={22} stroke-width={1} />
      </div>
    {/if}
    <button class="cover-pick-btn" onclick={onEdit} aria-label={t("playlist.editPlaylist")}>
      <Pencil size={14} stroke-width={1.5} />
    </button>
  </div>

  <div class="hero-meta">
    <div class="hero-name display" aria-label={t("common.playlistName")}>
      {pl.name}
    </div>
    <div class="hero-sub mono">
      {#if trackCount > 0}
        {trackCount}
        {trackCount === 1 ? t("library.song") : t("common.songs")} •
        {t("common.about")}
        {fmtTotalDuration(totalDur)}
      {:else}
        {t("playlist.zeroSongs")}
      {/if}
    </div>
  </div>

  <div class="hero-actions">
    <SearchInput value={q} placeholder={t("playlist.searchPlaceholder")} oninput={onQueryChange} />
    <button
      class="play-big"
      onclick={() => onPlay(false)}
      disabled={trackCount === 0}
      aria-label={t("common.play")}
    >
      <Play size={16} fill="currentColor" stroke-width={0} />
    </button>
    <button
      class="icon-btn diamond"
      onclick={() => onPlay(true)}
      disabled={trackCount === 0}
      aria-label={t("common.shuffle")}
    >
      <Shuffle size={14} stroke-width={1.5} />
    </button>
    <button
      class="icon-btn diamond"
      onclick={onAdd}
      disabled={downloadBusy}
      aria-label={t("playlist.addTracks")}
    >
      <Plus size={14} stroke-width={1.5} />
    </button>
    {#if downloadBusy}
      <button class="icon-btn diamond" onclick={onCancelDownload} aria-label={t("common.cancel")}>
        <X size={14} stroke-width={1.5} />
      </button>
    {/if}
  </div>
</div>

<style>
  .hero {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 18px;
    padding: 20px 2px 12px;
  }

  .hero-cover-wrap {
    position: relative;
    flex-shrink: 0;
    --hero-cover: 128px;
    width: var(--hero-cover);
    height: var(--hero-cover);
    border-radius: var(--radius-sm);
    overflow: hidden;
    background: var(--bg-raise);
    box-shadow:
      0 0 0 1px rgba(255, 255, 255, 0.07),
      var(--shadow-md);
  }

  .hero-cover {
    width: 100%;
    height: 100%;
    display: block;
    object-fit: cover;
  }

  .hero-cover-grid {
    width: 100%;
    height: 100%;
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0;
    background: var(--bg);
  }

  .hero-cover-tile {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
    background: var(--bg-raise);
  }

  .hero-cover-tile-empty {
    background: var(--placeholder-gradient);
  }

  .hero-cover.placeholder {
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--faint);
    background: var(--placeholder-gradient);
  }

  .cover-pick-btn {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--overlay-bg);
    border: none;
    border-radius: 0;
    color: #fff;
    cursor: pointer;
    opacity: 0;
    transition: opacity 0.15s;
  }

  .hero-cover-wrap:hover .cover-pick-btn,
  .cover-pick-btn:focus-visible {
    opacity: 1;
  }

  .hero-meta {
    flex: 1;
    min-width: 0;
  }

  .hero-name {
    width: 100%;
    font-size: 32px;
    line-height: 1.05;
    letter-spacing: -0.015em;
    color: var(--text);
    padding: 0 0 3px;
    margin-bottom: 6px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .hero-sub {
    font-size: 11.5px;
    color: var(--dim);
  }

  .hero-actions {
    display: flex;
    align-items: center;
    gap: 18px;
    align-self: flex-end;
    margin-bottom: 2px;
  }

  .play-big {
    width: 36px;
    height: 36px;
    border-radius: var(--radius-md);
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--accent);
    color: var(--accent-text);
    border: none;
    cursor: pointer;
    transform: rotate(45deg);
    transition:
      transform 0.15s,
      background 0.15s;
  }

  .play-big :global(svg) {
    transform: rotate(-45deg);
  }

  .play-big:hover:not(:disabled) {
    background: color-mix(in srgb, var(--accent) 82%, var(--text));
    box-shadow: 0 0 0 4px color-mix(in srgb, var(--accent) 22%, transparent);
  }

  .play-big:active:not(:disabled) {
    transform: rotate(45deg) scale(0.92);
  }

  .play-big:disabled {
    opacity: 0.4;
    cursor: default;
  }

  @container player (max-width: 760px) {
    .hero-cover-wrap {
      --hero-cover: 108px;
    }
  }

  @container player (max-width: 540px) {
    .hero {
      gap: 12px;
    }

    .hero-cover-wrap {
      --hero-cover: 92px;
    }

    .hero-name {
      font-size: 26px;
    }
  }
</style>
