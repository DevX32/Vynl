<script lang="ts">
  import { t, getLocale } from "@lib/i18n";
  import { fmtTotalDuration } from "@lib/util/format";
  import type { StatsSummary } from "@lib/stats/compute";

  let {
    summary,
    heroQuip,
    index,
  }: {
    summary: StatsSummary;
    heroQuip: string;
    index: number;
  } = $props();

  const minutes = $derived(Math.round(summary.seconds / 60));
</script>

<section class="panel hero">
  <div class="vinyl-decor" aria-hidden="true">
    <div class="vinyl-disc">
      <div class="vinyl-label"></div>
      <div class="vinyl-hole"></div>
    </div>
  </div>
  <p class="eyebrow mono">{t("stats.heroEyebrow")}</p>
  <h1 class="mega display">
    <span class="mega-line">{summary.year}</span>
    <span class="mega-line stroke">{t("stats.recapWord")}</span>
  </h1>
  <p class="hero-sub">{heroQuip}</p>
  <span class="hero-hint mono" class:gone={index !== 0} aria-hidden="true">
    {t("stats.scroll")}
  </span>
</section>

<section class="panel numbers">
  <p class="eyebrow mono">{t("stats.damageReport")}</p>
  <div class="big-stats">
    <div class="big-stat">
      <span class="big-num display">{summary.plays.toLocaleString(getLocale())}</span>
      <span class="big-label mono">{t("stats.plays")}</span>
    </div>
    <div class="big-stat">
      <span class="big-num display">{minutes.toLocaleString(getLocale())}</span>
      <span class="big-label mono">{t("stats.minutesLabel")}</span>
    </div>
    <div class="big-stat">
      <span class="big-num display">{fmtTotalDuration(summary.seconds)}</span>
      <span class="big-label mono">{t("stats.ofYourLife")}</span>
    </div>
  </div>
  <p class="quip">
    {(() => {
      const hours = Math.max(1, Math.round(summary.seconds / 3600));
      const key =
        hours < 10
          ? "stats.grassQuip1"
          : hours < 50
            ? "stats.grassQuip2"
            : hours < 200
              ? "stats.grassQuip3"
              : "stats.grassQuip4";
      return t(key, { hours });
    })()}
  </p>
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
  .hero {
    align-items: flex-start;
    position: relative;
  }
  .vinyl-decor {
    position: absolute;
    right: max(24px, 6vw);
    top: 50%;
    transform: translateY(-50%);
    width: min(34vw, 420px);
    aspect-ratio: 1;
    opacity: 0.55;
    pointer-events: none;
  }
  .vinyl-disc {
    width: 100%;
    height: 100%;
    border-radius: 50%;
    background:
      radial-gradient(
        circle at center,
        #8685ef 0 10%,
        #1a1a1f 10.5%,
        #1a1a1f 11%,
        transparent 11.5%
      ),
      repeating-radial-gradient(circle at center, #1b1b20 0 2px, #121215 2px 4px);
    box-shadow:
      0 0 0 1px rgba(255, 255, 255, 0.06),
      0 20px 60px rgba(0, 0, 0, 0.4);
    position: relative;
    animation: spin 18s linear infinite;
  }
  .vinyl-label {
    position: absolute;
    inset: 38%;
    border-radius: 50%;
    background: radial-gradient(circle at 35% 35%, #a5a4ff, #6f6ed8);
  }
  .vinyl-hole {
    position: absolute;
    left: 50%;
    top: 50%;
    width: 4%;
    height: 4%;
    transform: translate(-50%, -50%);
    border-radius: 50%;
    background: #0e0e10;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  @media (max-width: 760px) {
    .vinyl-decor {
      width: min(44vw, 220px);
      right: -8vw;
      opacity: 0.35;
    }
  }
  .mega {
    margin: 0;
    line-height: 0.82;
    letter-spacing: -0.05em;
  }
  .mega-line {
    display: block;
    font-size: clamp(88px, 18vw, 240px);
    color: var(--text);
    animation: slam 0.9s cubic-bezier(0.16, 1, 0.3, 1) both;
  }
  .mega-line.stroke {
    color: transparent;
    -webkit-text-stroke: 1.5px color-mix(in srgb, var(--text) 55%, transparent);
    animation-delay: 0.1s;
  }
  @keyframes slam {
    from {
      opacity: 0;
      transform: translateY(70px) skewY(3deg);
      filter: blur(6px);
    }
    to {
      opacity: 1;
      transform: none;
      filter: none;
    }
  }
  .hero-sub {
    margin: 28px 0 0;
    font-size: 15px;
    color: var(--dim);
    letter-spacing: 0.01em;
    animation: rise 0.8s 0.25s cubic-bezier(0.16, 1, 0.3, 1) both;
  }
  .hero-hint {
    position: absolute;
    left: 50%;
    bottom: 34px;
    transform: translateX(-50%);
    font-size: 9px;
    letter-spacing: 0.26em;
    text-transform: uppercase;
    color: rgb(255 255 255 / 0.42);
    pointer-events: none;
    opacity: 1;
    transition: opacity 0.4s ease;
  }

  .hero-hint.gone {
    opacity: 0;
  }

  .big-stats {
    display: flex;
    flex-wrap: wrap;
    gap: 28px 56px;
    margin: 10px 0 30px;
  }
  .big-stat {
    min-width: 140px;
  }
  .big-num {
    display: block;
    font-size: clamp(42px, 7vw, 96px);
    line-height: 0.95;
    letter-spacing: -0.03em;
    color: var(--text);
  }
  .big-label {
    display: block;
    margin-top: 10px;
    font-size: 10px;
    letter-spacing: 0.2em;
    text-transform: uppercase;
    color: var(--faint);
  }
  .quip {
    margin: 0;
    font-size: 14px;
    color: var(--dim);
    max-width: 420px;
    line-height: 1.6;
  }
</style>
