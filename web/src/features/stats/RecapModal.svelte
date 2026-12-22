<script lang="ts">
  import { t, tp } from "@lib/i18n";
  import { resolveDisplayName } from "@lib/app/nickname.svelte";
  import { getCurrentSettings } from "@state/settings.svelte";
  import type { StatsSummary } from "@lib/stats/compute";
  import TrackCover from "@components/TrackCover.svelte";
  import { renderRecapCard, type CardStyle } from "./recap/renderRecapCard";
  import RecapHeroPanel from "./recap/RecapHeroPanel.svelte";
  import RecapFeaturePanel from "./recap/RecapFeaturePanel.svelte";
  import RecapOutroPanels from "./recap/RecapOutroPanels.svelte";
  import RecapShareOverlay from "./recap/RecapShareOverlay.svelte";

  let {
    summary,
    onClose,
  }: {
    summary: StatsSummary;
    onClose: () => void;
  } = $props();

  let scroller = $state<HTMLDivElement>();
  let index = $state(0);
  let closing = $state(false);

  function close(): void {
    if (closing) return;
    closing = true;
    setTimeout(onClose, 420);
  }

  const topArtist = $derived(summary.topArtists[0] ?? null);
  const topTrack = $derived(summary.topTracks[0] ?? null);
  const topAlbum = $derived(summary.topAlbums[0] ?? null);
  const busiest = $derived(summary.busiestDay);
  const bgCover = $derived(topArtist?.cover ?? topTrack?.cover ?? topAlbum?.cover ?? null);
  const signature = $derived(resolveDisplayName(getCurrentSettings().displayName));

  const vibe = $derived.by(() => {
    const h = summary.peakHour;
    if (h < 0) return { label: t("stats.vibeAny"), sub: t("stats.vibeAnySub") };
    if (h >= 22 || h < 5) return { label: t("stats.vibeNight"), sub: t("stats.vibeNightSub") };
    if (h < 10) return { label: t("stats.vibeEarly"), sub: t("stats.vibeEarlySub") };
    if (h < 17) return { label: t("stats.vibeDay"), sub: t("stats.vibeDaySub") };
    return { label: t("stats.vibeGolden"), sub: t("stats.vibeGoldenSub") };
  });

  const heroQuipKey = $derived(
    summary.plays < 100
      ? "stats.heroSub1"
      : summary.plays < 1000
        ? "stats.heroSub2"
        : "stats.heroSub3",
  );
  const livedQuipKey = $derived(
    (topArtist?.plays ?? 0) < 50
      ? "stats.livedHere1"
      : (topArtist?.plays ?? 0) < 300
        ? "stats.livedHere2"
        : "stats.livedHere3",
  );
  const noSkipsQuipKey = $derived(
    (topAlbum?.plays ?? 0) < 50
      ? "stats.noSkips1"
      : (topAlbum?.plays ?? 0) < 300
        ? "stats.noSkips2"
        : "stats.noSkips3",
  );
  const slides = $derived.by(() => {
    const list: string[] = ["intro", "numbers"];
    if (topArtist) list.push("artist");
    if (topTrack) list.push("track");
    if (topAlbum) list.push("album");
    list.push("time");
    list.push("end");
    return list;
  });

  let shareOpen = $state(false);
  let shareStyle = $state<CardStyle>("sleeve");
  let sharePreview = $state<string | null>(null);
  let shareBusy = $state(false);
  let renderSeq = 0;

  async function refreshPreview(): Promise<void> {
    const seq = ++renderSeq;
    shareBusy = true;
    if (sharePreview) URL.revokeObjectURL(sharePreview);
    sharePreview = null;
    try {
      const blob = await renderRecapCard(shareStyle, {
        summary,
        topArtist,
        topTrack,
        topAlbum,
        vibeLabel: vibe.label,
        signature,
      });
      if (seq !== renderSeq || !shareOpen) return;
      if (blob) sharePreview = URL.createObjectURL(blob);
    } catch (err) {
      console.warn("share card render failed:", err);
      if (seq !== renderSeq || !shareOpen) return;
      sharePreview = null;
    } finally {
      if (seq === renderSeq) shareBusy = false;
    }
  }

  async function openShare(): Promise<void> {
    if (shareOpen || shareBusy) return;
    shareOpen = true;
    await refreshPreview();
  }

  async function pickStyle(style: CardStyle): Promise<void> {
    shareStyle = style;
    await refreshPreview();
  }

  function closeShare(): void {
    renderSeq++;
    shareOpen = false;
    if (sharePreview) {
      URL.revokeObjectURL(sharePreview);
      sharePreview = null;
    }
  }

  async function saveShare(): Promise<void> {
    shareBusy = true;
    try {
      const blob = await renderRecapCard(shareStyle, {
        summary,
        topArtist,
        topTrack,
        topAlbum,
        vibeLabel: vibe.label,
        signature,
      });
      if (!blob) return;
      const name = `vynl-recap-${summary.year}-${shareStyle}.png`;
      const picker = (
        window as unknown as {
          showSaveFilePicker?: (opts: unknown) => Promise<{
            createWritable: () => Promise<{
              write: (d: Blob) => Promise<void>;
              close: () => Promise<void>;
            }>;
          }>;
        }
      ).showSaveFilePicker;
      if (picker) {
        const handle = await picker({
          suggestedName: name,
          types: [{ description: "PNG image", accept: { "image/png": [".png"] } }],
        });
        const writable = await handle.createWritable();
        await writable.write(blob);
        await writable.close();
      } else {
        const a = document.createElement("a");
        a.href = URL.createObjectURL(blob);
        a.download = name;
        a.click();
        setTimeout(() => URL.revokeObjectURL(a.href), 4000);
      }
    } catch (err) {
      if (!(err instanceof DOMException && err.name === "AbortError")) {
        console.warn("share card save failed:", err);
      }
    } finally {
      shareBusy = false;
    }
  }

  function onScroll(): void {
    if (!scroller) return;
    const h = scroller.clientHeight || 1;
    index = Math.round(scroller.scrollTop / h);
  }

  function go(i: number): void {
    if (!scroller) return;
    scroller.scrollTo({ top: i * scroller.clientHeight, behavior: "smooth" });
  }

  function onKeydown(event: KeyboardEvent): void {
    if (event.key === "Escape") {
      event.preventDefault();
      if (shareOpen) closeShare();
      else close();
      return;
    }
    if (shareOpen) return;
    if (event.key === "ArrowDown" || event.key === "ArrowRight") {
      event.preventDefault();
      go(Math.min(index + 1, slides.length - 1));
    }
    if (event.key === "ArrowUp" || event.key === "ArrowLeft") {
      event.preventDefault();
      go(Math.max(index - 1, 0));
    }
  }

  function share(plays: number): string {
    const pct = summary.plays > 0 ? Math.round((plays / summary.plays) * 100) : 0;
    return t("stats.share", { pct: String(pct) });
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div
  class="recap"
  class:closing
  role="dialog"
  aria-modal="true"
  aria-label={t("stats.recapTitle", { year: summary.year })}
>
  <div class="bg" aria-hidden="true">
    {#if bgCover}
      <TrackCover src={bgCover} eager />
    {/if}
    <div class="bg-scrim"></div>
    <div class="bg-noise"></div>
  </div>

  <header class="chrome">
    <div class="chrome-left">
      <span class="mono chrome-label">VYNL // RECAP</span>
    </div>
    <span></span>
  </header>

  <div class="scroller" bind:this={scroller} onscroll={onScroll}>
    <RecapHeroPanel {summary} heroQuip={t(heroQuipKey)} {index} />

    {#if topArtist}
      <RecapFeaturePanel
        eyebrow={t("stats.yourPerson")}
        title={topArtist.name}
        meta={share(topArtist.plays)}
        note={t(livedQuipKey)}
        cover={topArtist.cover}
        placeholderGlyph={topArtist.name.trim().charAt(0).toUpperCase() || "-"}
      />
    {/if}

    {#if topTrack}
      <RecapFeaturePanel
        eyebrow={t("stats.onRepeat")}
        title={topTrack.title}
        sub={topTrack.artist}
        meta={tp("stats.playsCount", topTrack.plays, { n: topTrack.plays })}
        cover={topTrack.cover}
        flip
      />
    {/if}

    {#if topAlbum}
      <RecapFeaturePanel
        eyebrow={t("stats.albumEra")}
        title={topAlbum.name}
        meta={share(topAlbum.plays)}
        note={t(noSkipsQuipKey)}
        cover={topAlbum.cover}
      />
    {/if}

    <RecapOutroPanels {summary} {vibe} {busiest} onClose={close} onShare={() => void openShare()} />
  </div>

  <div class="dots" aria-hidden="true">
    {#each slides as _, i}
      <button
        class="dot"
        class:active={i === index}
        onclick={() => go(i)}
        tabindex="-1"
        aria-label={t("stats.slide", { n: i + 1 })}
      ></button>
    {/each}
  </div>

  {#if shareOpen}
    <RecapShareOverlay
      busy={shareBusy}
      preview={sharePreview}
      style={shareStyle}
      onClose={closeShare}
      onPickStyle={(s) => void pickStyle(s)}
      onSave={() => void saveShare()}
    />
  {/if}
</div>

<style>
  .recap {
    position: fixed;
    inset: 0;
    z-index: 1000;
    background: #08080a;
    color: var(--text);
    overflow: hidden;
    animation: recap-in 0.75s cubic-bezier(0.16, 1, 0.3, 1) both;
  }
  .recap.closing {
    animation: recap-out 0.42s cubic-bezier(0.4, 0, 1, 1) both;
    pointer-events: none;
  }
  @keyframes recap-in {
    from {
      opacity: 0;
      transform: scale(1.03);
      filter: blur(10px) saturate(0.2);
    }
    to {
      opacity: 1;
      transform: none;
      filter: none;
    }
  }
  @keyframes recap-out {
    from {
      opacity: 1;
      transform: none;
      filter: none;
    }
    to {
      opacity: 0;
      transform: scale(1.02) translateY(20px);
      filter: blur(8px);
    }
  }
  .bg {
    position: absolute;
    inset: 0;
    z-index: 0;
  }
  .bg :global(.track-cover) {
    width: 100%;
    height: 100%;
    --cover-size: 100%;
  }
  .bg :global(img) {
    width: 100%;
    height: 100%;
    object-fit: cover;
    filter: blur(60px) saturate(0.6) brightness(0.35);
    transform: scale(1.2);
  }
  .bg-scrim {
    position: absolute;
    inset: 0;
    background:
      radial-gradient(
        ellipse 80% 60% at 50% 0%,
        color-mix(in srgb, var(--accent) 18%, transparent),
        transparent 70%
      ),
      linear-gradient(180deg, rgba(8, 8, 10, 0.3) 0%, rgba(8, 8, 10, 0.75) 100%);
  }
  .bg-noise {
    position: absolute;
    inset: 0;
    opacity: 0.06;
    background-image: url("data:image/svg+xml,%3Csvg viewBox='0 0 200 200' xmlns='http://www.w3.org/2000/svg'%3E%3Cfilter id='n'%3E%3CfeTurbulence type='fractalNoise' baseFrequency='0.9' numOctaves='4' stitchTiles='stitch'/%3E%3C/filter%3E%3Crect width='100%25' height='100%25' filter='url(%23n)'/%3E%3C/svg%3E");
  }
  .chrome {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    z-index: 5;
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    padding: 18px 24px;
    pointer-events: none;
  }
  .chrome > * {
    pointer-events: auto;
  }
  .chrome-left {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .chrome-label {
    font-size: 10px;
    letter-spacing: 0.22em;
    color: var(--dim);
  }
  .scroller {
    position: relative;
    z-index: 2;
    height: 100%;
    overflow-y: auto;
    scroll-snap-type: y mandatory;
    scroll-behavior: smooth;
    scrollbar-width: none;
  }
  .scroller::-webkit-scrollbar {
    display: none;
  }
  .dots {
    position: absolute;
    right: 20px;
    top: 50%;
    transform: translateY(-50%);
    z-index: 5;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
  }
  .dot {
    width: 3px;
    height: 3px;
    border-radius: 999px;
    border: none;
    padding: 0;
    background: rgba(255, 255, 255, 0.2);
    cursor: pointer;
    transition:
      height 0.25s ease,
      background 0.25s ease;
  }
  .dot:hover {
    background: rgba(255, 255, 255, 0.5);
  }
  .dot.active {
    height: 14px;
    background: var(--accent);
  }
  @media (max-width: 760px) {
    .dots {
      right: 10px;
    }
  }
</style>
