<script lang="ts">
  import { fly } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { X } from "lucide-svelte";
  import { t, tp, getLocale } from "@lib/i18n";
  import { fmtTotalDuration } from "@lib/util/format";
  import type { StatsSummary } from "@lib/stats/compute";
  import ModalShell from "@components/ModalShell.svelte";
  import Button from "@components/Button.svelte";
  import TrackCover from "@components/TrackCover.svelte";

  let {
    summary,
    onClose,
  }: {
    summary: StatsSummary;
    onClose: () => void;
  } = $props();

  const slides = $derived.by(() => {
    const kinds: string[] = ["intro"];
    if (summary.topArtists[0]) kinds.push("artist");
    if (summary.topTracks[0]) kinds.push("track");
    if (summary.topAlbums[0]) kinds.push("album");
    kinds.push("day");
    return kinds;
  });

  let index = $state(0);
  let direction = $state(1);
  const kind = $derived(slides[index]);
  const last = $derived(index === slides.length - 1);
  const busiest = $derived(summary.busiestDay);

  function go(next: number): void {
    if (next < 0 || next >= slides.length) return;
    direction = next > index ? 1 : -1;
    index = next;
  }

  function onKeydown(event: KeyboardEvent): void {
    if (event.key === "ArrowRight") {
      event.preventDefault();
      go(index + 1);
    } else if (event.key === "ArrowLeft") {
      event.preventDefault();
      go(index - 1);
    }
  }

  function fmtMonth(date: string): string {
    const [year, month, day] = date.split("-").map(Number);
    return new Date(year, month - 1, day).toLocaleDateString(getLocale(), { month: "short" });
  }

  function fmtWeekday(date: string): string {
    const [year, month, day] = date.split("-").map(Number);
    return new Date(year, month - 1, day).toLocaleDateString(getLocale(), {
      weekday: "long",
    });
  }

  function share(plays: number): string {
    const pct = summary.plays > 0 ? Math.round((plays / summary.plays) * 100) : 0;
    return t("stats.share", { pct: String(pct) });
  }
</script>

<svelte:window onkeydown={onKeydown} />

<ModalShell
  ariaLabel={t("stats.recapTitle", { year: summary.year })}
  {onClose}
  panelClass="recap-panel"
>
  {#snippet header()}
    <div class="top">
      <span class="top-label mono">{t("stats.recapTitle", { year: summary.year })}</span>
      <button class="icon-btn close-btn" onclick={onClose} aria-label={t("common.close")}>
        <X size={12} stroke-width={1.6} />
      </button>
    </div>
  {/snippet}

  <div class="stage">
    {#key kind}
      <div
        class="slide"
        in:fly={{ x: direction * 26, duration: 260, easing: cubicOut }}
        out:fly={{ x: direction * -16, duration: 140, easing: cubicOut }}
      >
        {#if kind === "intro"}
          <div class="copy">
            <span class="kicker mono">{t("stats.recapIntro")}</span>
            <span class="year display">{summary.year}</span>
            <div class="totals">
              <span class="total display">{summary.plays.toLocaleString()}</span>
              <span class="total-label mono">{t("stats.plays")}</span>
              <span class="sep">·</span>
              <span class="total-label mono">{fmtTotalDuration(summary.seconds)}</span>
            </div>
          </div>
        {:else if kind === "artist" && summary.topArtists[0]}
          {@const artist = summary.topArtists[0]}
          <div class="tile" class:art={!!artist.cover}>
            {#if artist.cover}
              <TrackCover src={artist.cover} eager />
            {:else}
              <span class="glyph display">
                {artist.name.trim().charAt(0).toUpperCase() || "-"}
              </span>
            {/if}
          </div>
          <div class="copy">
            <span class="kicker mono">{t("stats.topArtist")}</span>
            <span class="title display">{artist.name}</span>
            <span class="meta mono">{share(artist.plays)}</span>
          </div>
        {:else if kind === "track" && summary.topTracks[0]}
          {@const track = summary.topTracks[0]}
          <div class="tile art">
            <TrackCover src={track.cover} eager />
          </div>
          <div class="copy">
            <span class="kicker mono">{t("stats.topTrack")}</span>
            <span class="title display">{track.title}</span>
            <span class="sub">{track.artist}</span>
          </div>
        {:else if kind === "album" && summary.topAlbums[0]}
          {@const album = summary.topAlbums[0]}
          <div class="tile art">
            <TrackCover src={album.cover} eager />
          </div>
          <div class="copy">
            <span class="kicker mono">{t("stats.topAlbum")}</span>
            <span class="title display">{album.name}</span>
            <span class="meta mono">{share(album.plays)}</span>
          </div>
        {:else if kind === "day"}
          <div class="tile cal">
            {#if busiest}
              <span class="cal-month mono">{fmtMonth(busiest.date)}</span>
              <span class="glyph day-glyph display">{Number(busiest.date.slice(8))}</span>
            {:else}
              <span class="glyph day-glyph display">—</span>
            {/if}
          </div>
          <div class="copy">
            <span class="kicker mono">{t("stats.recapDay")}</span>
            <span class="title display">{busiest ? fmtWeekday(busiest.date) : "—"}</span>
            <span class="sub">
              {t("stats.recapHour")} · {String(summary.peakHour).padStart(2, "0")}:00
            </span>
            {#if busiest}
              <span class="meta mono">
                {tp("stats.playsCount", busiest.plays, { n: busiest.plays })}
              </span>
            {/if}
          </div>
        {/if}
      </div>
    {/key}
  </div>

  <div class="nav">
    <Button size="sm" onclick={() => go(index - 1)} disabled={index === 0}>
      {t("stats.back")}
    </Button>
    <div class="steps" aria-hidden="true">
      {#each slides as _, i (i)}
        <span class="step" class:active={i === index}></span>
      {/each}
    </div>
    <Button variant="primary" size="sm" onclick={() => (last ? onClose() : go(index + 1))}>
      {last ? t("stats.done") : t("stats.next")}
    </Button>
  </div>
</ModalShell>

<style>
  :global(.recap-panel) {
    width: min(640px, calc(100vw - 40px));
    background: var(--bg);
  }

  .top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 13px 16px;
    border-bottom: 1px solid var(--line);
  }

  .top-label {
    font-size: 10px;
    letter-spacing: 0.18em;
    text-transform: uppercase;
    color: var(--faint);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .stage {
    position: relative;
    height: 330px;
    overflow: hidden;
    background: var(--bg);
  }

  .slide {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    gap: 30px;
    padding: 30px 36px;
  }

  .copy {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .kicker {
    font-size: 9.5px;
    letter-spacing: 0.2em;
    text-transform: uppercase;
    color: var(--faint);
    margin-bottom: 4px;
  }

  .year {
    font-size: clamp(80px, 16vw, 132px);
    line-height: 0.86;
    letter-spacing: -0.05em;
    color: var(--text);
  }

  .totals {
    display: flex;
    align-items: baseline;
    flex-wrap: wrap;
    gap: 4px 8px;
    margin-top: 12px;
  }

  .total {
    font-size: 22px;
    line-height: 1;
    color: var(--text);
  }

  .total-label {
    font-size: 9.5px;
    letter-spacing: 0.16em;
    text-transform: uppercase;
    color: var(--faint);
  }

  .sep {
    color: var(--line-strong);
  }

  .tile {
    width: 184px;
    height: 184px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
    background:
      radial-gradient(130% 130% at 30% 15%, var(--accent-soft) 0%, transparent 72%), var(--surface);
    overflow: hidden;
  }

  .tile.cal {
    flex-direction: column;
    gap: 6px;
  }

  .tile.art {
    --cover-size: 100%;
    border-color: transparent;
    background: none;
  }

  .glyph {
    font-size: 78px;
    line-height: 1;
    letter-spacing: -0.04em;
    color: var(--accent);
    text-transform: uppercase;
  }

  .cal-month {
    font-size: 11px;
    letter-spacing: 0.2em;
    text-transform: uppercase;
    color: var(--faint);
  }

  .day-glyph {
    font-size: 72px;
  }

  .title {
    font-size: clamp(26px, 4.4vw, 38px);
    line-height: 1.06;
    letter-spacing: -0.02em;
    color: var(--text);
    overflow-wrap: anywhere;
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .sub {
    font-size: 14px;
    color: var(--dim);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .meta {
    margin-top: 8px;
    font-size: 9.5px;
    letter-spacing: 0.16em;
    text-transform: uppercase;
    color: var(--faint);
  }

  .nav {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 12px 16px;
    border-top: 1px solid var(--line);
  }

  .steps {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
  }

  .step {
    width: 24px;
    height: 3px;
    border-radius: 999px;
    background: var(--line-strong);
    transition:
      width 0.25s ease,
      background 0.2s ease;
  }

  .step.active {
    width: 36px;
    background: var(--accent);
  }

  @media (max-width: 620px) {
    :global(.recap-panel) {
      width: calc(100vw - 24px);
    }

    .stage {
      height: 300px;
    }

    .slide {
      gap: 20px;
      padding: 24px 22px;
    }

    .tile {
      width: 136px;
      height: 136px;
    }

    .glyph {
      font-size: 58px;
    }

    .day-glyph {
      font-size: 54px;
    }

    .title {
      font-size: 24px;
    }

    .year {
      font-size: 84px;
    }
  }
</style>
