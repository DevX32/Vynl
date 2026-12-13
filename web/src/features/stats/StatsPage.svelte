<script lang="ts">
  import { BarChart3 } from "lucide-svelte";
  import { t, tp, getLocale } from "@lib/i18n";
  import { fmtTotalDuration } from "@lib/util/format";
  import { getStatsSummary, getStatsYears } from "@state/stats.svelte";
  import TrackCover from "@components/TrackCover.svelte";
  import RecapModal from "./RecapModal.svelte";

  const currentYear = new Date().getFullYear();
  const years = $derived(getStatsYears());
  let picked = $state(currentYear);
  const year = $derived(years.includes(picked) ? picked : (years[0] ?? picked));
  const summary = $derived(getStatsSummary(year));

  let recapOpen = $state(false);

  const maxHour = $derived(summary ? Math.max(...summary.hours, 1) : 1);

  function fmtDay(date: string): string {
    const [year, month, day] = date.split("-").map(Number);
    return new Date(year, month - 1, day).toLocaleDateString(getLocale(), {
      month: "long",
      day: "numeric",
    });
  }
</script>

<section class="stats-page">
  <div class="head">
    <div>
      <div class="kicker mono">VYNL</div>
      <div class="title display">{t("nav.statistics")}</div>
    </div>
    <div class="head-right">
      {#if years.length > 1}
        <div class="years">
          {#each years as y (y)}
            <button
              class="year-chip mono"
              class:active={y === year}
              aria-pressed={y === year}
              onclick={() => (picked = y)}
            >
              {y}
            </button>
          {/each}
        </div>
      {/if}
    </div>
  </div>

  <div class="body">
    {#if summary}
      <div class="hero">
        <div class="hero-copy">
          <span class="hero-year display">{summary.year}</span>
          <div class="metrics">
            <div class="metric">
              <span class="metric-value display">{summary.plays.toLocaleString()}</span>
              <span class="metric-label mono">{t("stats.plays")}</span>
            </div>
            <div class="metric">
              <span class="metric-value display">{fmtTotalDuration(summary.seconds)}</span>
              <span class="metric-label mono">{t("stats.time")}</span>
            </div>
          </div>
        </div>
        <button class="recap-link" onclick={() => (recapOpen = true)}>{t("stats.recap")}</button>
      </div>

      <div class="grid">
        <section class="panel">
          <h2 class="panel-title mono">{t("stats.topArtists")}</h2>
          <ol class="track-list">
            {#each summary.topArtists as artist, i (artist.name)}
              <li
                class="track-row"
                title={tp("stats.playsCount", artist.plays, { n: artist.plays })}
              >
                <span class="rank mono">{String(i + 1).padStart(2, "0")}</span>
                <span class="cover-sm"><TrackCover src={artist.cover} /></span>
                <span class="row-main">
                  <span class="row-title">{artist.name}</span>
                </span>
              </li>
            {/each}
          </ol>
        </section>

        <section class="panel">
          <h2 class="panel-title mono">{t("stats.topTracks")}</h2>
          <ol class="track-list">
            {#each summary.topTracks as track, i (track.title + track.artist)}
              <li class="track-row">
                <span class="rank mono">{String(i + 1).padStart(2, "0")}</span>
                <span class="cover-sm"><TrackCover src={track.cover} /></span>
                <span class="row-main">
                  <span class="row-title">{track.title}</span>
                  <span class="row-sub">{track.artist}</span>
                </span>
              </li>
            {/each}
          </ol>
        </section>

        <section class="panel">
          <h2 class="panel-title mono">{t("stats.topAlbums")}</h2>
          <ol class="track-list">
            {#each summary.topAlbums as album, i (album.name)}
              <li class="track-row" title={tp("stats.playsCount", album.plays, { n: album.plays })}>
                <span class="rank mono">{String(i + 1).padStart(2, "0")}</span>
                <span class="cover-sm"><TrackCover src={album.cover} /></span>
                <span class="row-main">
                  <span class="row-title">{album.name}</span>
                </span>
              </li>
            {/each}
          </ol>
        </section>

        <section class="panel rhythm-panel">
          <h2 class="panel-title mono">{t("stats.rhythm")}</h2>
          <div class="rhythm-body">
            <div class="chart">
              <div class="bars">
                {#each summary.hours as count, hour (hour)}
                  <span class="slot" class:peak={hour === summary.peakHour}>
                    <span
                      class="bar"
                      style:height={`${Math.max(3, (count / maxHour) * 100)}%`}
                      title={`${String(hour).padStart(2, "0")}:00 · ${count}`}
                    ></span>
                  </span>
                {/each}
              </div>
              <div class="ticks mono">
                {#each summary.hours as _, hour (hour)}
                  <span class="tick">
                    {hour % 6 === 0 || hour === 23 ? String(hour).padStart(2, "0") : ""}
                  </span>
                {/each}
              </div>
            </div>
            <div class="facts">
              <div class="fact">
                <span class="fact-label mono">{t("stats.recapHour")}</span>
                <span class="fact-value display">
                  {summary.peakHour >= 0
                    ? String(summary.peakHour).padStart(2, "0") + ":00"
                    : "--:--"}
                </span>
              </div>
              {#if summary.busiestDay}
                <div class="fact">
                  <span class="fact-label mono">{t("stats.recapDay")}</span>
                  <span class="fact-value display">{fmtDay(summary.busiestDay.date)}</span>
                </div>
              {/if}
            </div>
          </div>
        </section>
      </div>
    {:else}
      <div class="empty">
        <BarChart3 size={30} stroke-width={1.25} />
        <span class="empty-title display">{t("stats.emptyTitle")}</span>
        <span class="empty-hint">{t("stats.emptyHint")}</span>
      </div>
    {/if}
  </div>
</section>

{#if recapOpen && summary}
  <RecapModal {summary} onClose={() => (recapOpen = false)} />
{/if}

<style>
  .stats-page {
    height: 100%;
    display: flex;
    flex-direction: column;
  }

  .head {
    flex-shrink: 0;
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 16px;
    padding: 20px 0 6px;
  }

  .head-right {
    display: flex;
    align-items: center;
    gap: 16px;
    flex-wrap: wrap;
    margin-left: auto;
  }

  .years {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }

  .year-chip {
    padding: 4px 9px;
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--faint);
    font-size: 10px;
    letter-spacing: 0.08em;
    cursor: pointer;
    transition:
      color 0.15s,
      background 0.15s,
      border-color 0.15s;
  }

  .year-chip:hover {
    color: var(--text);
    background: var(--bg-raise);
  }

  .year-chip.active {
    color: var(--accent);
    border-color: var(--line);
    background: var(--bg-raise);
  }

  .kicker {
    font-size: 10px;
    color: var(--faint);
    letter-spacing: 0.2em;
    margin-bottom: 8px;
  }

  .title {
    font-size: 34px;
    line-height: 1;
  }

  .body {
    flex: 1;
    min-height: 0;
    padding: 16px 0 24px;
    overflow-y: auto;
    scrollbar-width: none;
  }

  .body::-webkit-scrollbar {
    display: none;
  }

  .hero {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 20px;
    padding: 24px;
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
    background:
      radial-gradient(120% 160% at 100% 0%, var(--accent-soft) 0%, transparent 60%), var(--surface);
  }

  .hero-copy {
    display: flex;
    align-items: flex-end;
    gap: 28px;
    min-width: 0;
  }

  .hero-year {
    font-size: clamp(52px, 7vw, 88px);
    line-height: 0.85;
    color: var(--text);
    letter-spacing: -0.03em;
  }

  .metrics {
    display: flex;
    gap: 28px;
    padding-bottom: 4px;
  }

  .metric {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .metric-value {
    font-size: 24px;
    line-height: 1.1;
    color: var(--text);
  }

  .metric-label {
    font-size: 9.5px;
    letter-spacing: 0.16em;
    text-transform: uppercase;
    color: var(--faint);
  }

  .recap-link {
    padding: 9px 16px;
    flex-shrink: 0;
    align-self: flex-end;
    background: transparent;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
    color: var(--dim);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.1em;
    text-transform: uppercase;
    cursor: pointer;
    transition:
      color 0.15s ease,
      border-color 0.15s ease,
      background 0.15s ease;
  }

  .recap-link:hover {
    color: var(--text);
    border-color: var(--dim);
    background: var(--bg-hover);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
    margin-top: 12px;
  }

  .panel {
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
    background: var(--surface);
    padding: 18px;
    min-width: 0;
  }

  .panel-title {
    font-size: 10px;
    letter-spacing: 0.16em;
    text-transform: uppercase;
    color: var(--faint);
    margin: 0 0 12px;
    font-weight: 400;
  }

  .track-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .track-row {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 7px 4px;
    border-radius: var(--radius-sm);
  }

  .track-row:hover {
    background: var(--bg-raise);
  }

  .rank {
    width: 18px;
    flex-shrink: 0;
    font-size: 10px;
    color: var(--faint);
  }

  .cover-sm {
    display: flex;
    --cover-size: 34px;
    flex-shrink: 0;
  }

  .row-main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }

  .row-title {
    font-size: 13px;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .row-sub {
    font-size: 10.5px;
    color: var(--faint);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .rhythm-panel {
    display: flex;
    flex-direction: column;
  }

  .rhythm-body {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-height: 0;
  }

  .chart {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 7px;
  }

  .bars {
    flex: 1;
    min-height: 96px;
    display: flex;
    align-items: flex-end;
    gap: 3px;
    padding-top: 8px;
    background-image: repeating-linear-gradient(
      to top,
      transparent 0,
      transparent calc(25% - 1px),
      var(--line) calc(25% - 1px),
      var(--line) 25%
    );
  }

  .slot {
    flex: 1;
    min-width: 2px;
    height: 100%;
    display: flex;
    align-items: flex-end;
  }

  .bar {
    width: 100%;
    min-height: 2px;
    border-radius: 1px 1px 0 0;
    background: var(--line-strong);
    transition:
      background 0.15s,
      height 0.25s ease;
  }

  .slot:hover .bar {
    background: var(--dim);
  }

  .slot.peak .bar {
    background: var(--accent);
  }

  .ticks {
    display: flex;
    gap: 3px;
    font-size: 8.5px;
    color: var(--faint);
  }

  .tick {
    flex: 1;
    min-width: 2px;
    text-align: center;
    white-space: nowrap;
  }

  .facts {
    display: flex;
    flex-direction: row;
    gap: 28px;
    padding-top: 14px;
    border-top: 1px solid var(--line);
  }

  .fact {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .fact-label {
    font-size: 9px;
    letter-spacing: 0.16em;
    text-transform: uppercase;
    color: var(--faint);
  }

  .fact-value {
    font-size: 19px;
    line-height: 1.1;
    color: var(--text);
  }

  .empty {
    height: 100%;
    min-height: 320px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    color: var(--faint);
    text-align: center;
  }

  .empty-title {
    font-size: 20px;
    color: var(--text);
  }

  .empty-hint {
    font-size: 12px;
    max-width: 300px;
    line-height: 1.5;
  }

  @container player (max-width: 900px) {
    .grid {
      grid-template-columns: 1fr;
    }

    .hero {
      flex-direction: column;
      align-items: flex-start;
    }

    .hero-copy {
      flex-wrap: wrap;
      gap: 16px;
    }
  }

  @container player (max-width: 560px) {
    .hero {
      padding: 18px;
    }

    .metrics {
      gap: 18px;
    }
  }
</style>
