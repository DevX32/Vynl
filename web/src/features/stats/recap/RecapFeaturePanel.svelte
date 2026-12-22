<script lang="ts">
  import TrackCover from "@components/TrackCover.svelte";

  let {
    eyebrow,
    title,
    sub = null,
    meta,
    note = null,
    cover = null,
    flip = false,
    placeholderGlyph = null,
  }: {
    eyebrow: string;
    title: string;
    sub?: string | null;
    meta: string;
    note?: string | null;
    cover?: string | null;
    flip?: boolean;
    placeholderGlyph?: string | null;
  } = $props();
</script>

<section class="panel feature" class:flip>
  <div class="feature-art" class:placeholder={placeholderGlyph !== null && !cover}>
    {#if cover}
      <TrackCover src={cover} eager />
    {:else if placeholderGlyph !== null}
      <span class="glyph display">
        {placeholderGlyph}
      </span>
    {:else}
      <TrackCover src={cover} eager />
    {/if}
  </div>
  <div class="feature-copy">
    <p class="eyebrow mono">{eyebrow}</p>
    <h2 class="feature-title display">{title}</h2>
    {#if sub}
      <p class="feature-sub">{sub}</p>
    {/if}
    <p class="feature-meta mono">{meta}</p>
    {#if note}
      <p class="feature-note">{note}</p>
    {/if}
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
  .feature {
    flex-direction: row;
    align-items: center;
    gap: clamp(24px, 5vw, 72px);
  }
  .feature.flip {
    flex-direction: row-reverse;
  }
  .feature-art {
    width: min(38vw, 420px);
    min-width: 200px;
    aspect-ratio: 1;
    flex-shrink: 0;
    border-radius: 2px;
    overflow: hidden;
    background: var(--surface);
    --cover-size: 100%;
  }
  .feature-art :global(.track-cover) {
    width: 100%;
    height: 100%;
  }
  .feature-art :global(img) {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .feature-art.placeholder {
    display: grid;
    place-items: center;
  }
  .glyph {
    font-size: 120px;
    color: var(--accent);
    line-height: 1;
  }
  .feature-copy {
    min-width: 0;
    max-width: 640px;
  }
  .feature-title {
    margin: 0;
    font-size: clamp(36px, 6vw, 88px);
    line-height: 0.95;
    letter-spacing: -0.03em;
    color: var(--text);
    overflow-wrap: anywhere;
  }
  .feature-sub {
    margin: 14px 0 0;
    font-size: 18px;
    color: var(--dim);
  }
  .feature-meta {
    margin: 18px 0 0;
    font-size: 10px;
    letter-spacing: 0.18em;
    text-transform: uppercase;
    color: var(--faint);
  }
  .feature-note {
    margin: 18px 0 0;
    font-size: 14px;
    color: var(--dim);
    font-style: italic;
  }
  @media (max-width: 760px) {
    .feature,
    .feature.flip {
      flex-direction: column;
      align-items: flex-start;
    }
    .feature-art {
      width: min(100%, 340px);
      min-width: 0;
    }
  }
</style>
