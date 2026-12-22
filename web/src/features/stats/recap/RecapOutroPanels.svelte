<script lang="ts">
  import { Share2 } from "lucide-svelte";
  import { t, tp, getLocale } from "@lib/i18n";
  import type { StatsSummary } from "@lib/stats/compute";

  let {
    summary,
    vibe,
    busiest,
    onClose,
    onShare,
  }: {
    summary: StatsSummary;
    vibe: { label: string; sub: string };
    busiest: { date: string; plays: number } | null;
    onClose: () => void;
    onShare: () => void;
  } = $props();

  function fmtMonth(date: string): string {
    const [year, month, day] = date.split("-").map(Number);
    return new Date(year, month - 1, day).toLocaleDateString(getLocale(), {
      month: "long",
      day: "numeric",
    });
  }
</script>

<section class="panel time">
  <p class="eyebrow mono">{t("stats.yourClock")}</p>
  <div class="time-grid">
    <div class="time-card">
      <span class="time-big display">
        {summary.peakHour >= 0
          ? `${summary.peakHour % 12 || 12} ${summary.peakHour < 12 ? "AM" : "PM"}`
          : "--:--"}
      </span>
      <span class="time-label mono">{t("stats.recapHour")}</span>
    </div>
    <div class="time-card accent">
      <span class="time-big display">{vibe.label}</span>
      <span class="time-label mono">{vibe.sub}</span>
    </div>
    <div class="time-card">
      <div class="time-card">
        <span class="time-label mono">
          {busiest
            ? tp("stats.playsCount", busiest.plays, { n: busiest.plays })
            : t("stats.recapDay")}
        </span>
      </div>
    </div>
    <div class="bars" aria-hidden="true">
      {#each summary.hours as count, h}
        {@const max = Math.max(...summary.hours, 1)}
        <div class="bar-wrap">
          <div
            class="bar"
            style="height:{count > 0 ? Math.max(4, (count / max) * 100) : 0}%"
            class:peak={h === summary.peakHour}
          ></div>
        </div>
      {/each}
    </div>
    <div class="bar-labels mono" aria-hidden="true">
      <span>00</span><span>06</span><span>12</span><span>18</span><span>23</span>
    </div>
  </div>
</section>

<section class="panel end">
  <p class="eyebrow mono">vynl {summary.year}</p>
  <h2 class="end-title display">
    {t("stats.sameTime")}<br /><span class="stroke">{t("stats.nextYear")}</span>
  </h2>
  <div class="end-actions">
    <button class="done-btn" onclick={onClose}>{t("stats.done")}</button>
    <button class="share-btn" onclick={onShare}>
      <Share2 size={15} stroke-width={1.6} />
      <span>{t("stats.shareCta")}</span>
    </button>
  </div>
</section>

<style>
  .panel {
    min-height: 100%;
    scroll-snap-align: start;
    display: flex;
    flex-direction: column;
    justify-content: center;
    padding: 90px max(24px, 8vw) 70px;
    box-sizing: border-box;
  }
  .eyebrow {
    font-size: 10px;
    letter-spacing: 0.28em;
    text-transform: uppercase;
    color: var(--accent);
    margin: 0 0 18px;
    animation: rise 0.7s 0.15s cubic-bezier(0.16, 1, 0.3, 1) both;
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(18px);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }
  .time-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 16px;
    margin: 10px 0 32px;
    width: min(100%, 980px);
  }
  .time-card {
    padding: 22px 0;
    border-top: 1px solid var(--line-strong);
  }
  .time-card.accent .time-big {
    color: var(--accent);
  }
  .time-big {
    display: block;
    font-size: clamp(28px, 4.5vw, 64px);
    line-height: 1;
    letter-spacing: -0.02em;
    color: var(--text);
    overflow-wrap: anywhere;
  }
  .time-label {
    display: block;
    margin-top: 12px;
    font-size: 10px;
    letter-spacing: 0.16em;
    text-transform: uppercase;
    color: var(--faint);
    line-height: 1.6;
  }
  .bars {
    display: grid;
    grid-template-columns: repeat(24, 1fr);
    gap: 4px;
    align-items: end;
    height: 120px;
    width: min(100%, 980px);
  }
  .bar-wrap {
    height: 100%;
    display: flex;
    align-items: flex-end;
  }
  .bar {
    width: 100%;
    background: rgba(255, 255, 255, 0.12);
    border-radius: 1px;
    min-height: 2px;
    transition: height 0.3s ease;
  }
  .bar.peak {
    background: var(--accent);
    box-shadow: 0 0 18px color-mix(in srgb, var(--accent) 40%, transparent);
  }
  .bar-labels {
    display: flex;
    justify-content: space-between;
    width: min(100%, 980px);
    margin-top: 10px;
    font-size: 9px;
    letter-spacing: 0.1em;
    color: var(--faint);
  }
  .end-title {
    margin: 0;
    font-size: clamp(52px, 9vw, 140px);
    line-height: 0.88;
    letter-spacing: -0.04em;
    color: var(--text);
  }
  .stroke {
    color: transparent;
    -webkit-text-stroke: 1.5px color-mix(in srgb, var(--text) 55%, transparent);
  }
  .done-btn {
    margin-top: 36px;
    align-self: flex-start;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    padding: 14px 24px;
    background: var(--text);
    color: #0e0e10;
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.16em;
    text-transform: uppercase;
    cursor: pointer;
    transition:
      background 0.2s ease,
      color 0.2s ease,
      border-color 0.2s ease,
      transform 0.15s ease;
  }
  .done-btn:hover {
    background: var(--accent);
    color: #0e0e10;
  }
  .done-btn:active {
    transform: scale(0.98);
  }
  .end-actions {
    display: flex;
    gap: 12px;
    align-items: center;
    margin-top: 36px;
    flex-wrap: wrap;
  }
  .end-actions .done-btn {
    margin-top: 0;
  }
  .share-btn {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    padding: 14px 24px;
    background: transparent;
    color: var(--text);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.16em;
    text-transform: uppercase;
    cursor: pointer;
    transition:
      background 0.2s ease,
      border-color 0.2s ease,
      color 0.2s ease,
      transform 0.15s ease;
  }
  .share-btn:hover {
    background: var(--surface);
    border-color: var(--dim);
  }
  .share-btn:active {
    transform: scale(0.98);
  }
  @media (max-width: 760px) {
    .time-grid {
      grid-template-columns: 1fr;
      gap: 0;
    }
  }
</style>
