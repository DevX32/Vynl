<script lang="ts">
  import { blobSrc } from "@lib/util/format";

  let {
    path,
    alt = "",
    showGlow = false,
  }: {
    path: string | null | undefined;
    alt?: string;
    showGlow?: boolean;
  } = $props();
</script>

<div class="art-backdrop" aria-hidden="true">
  <img class="art-backdrop-img" use:blobSrc={path} {alt} decoding="async" />
  {#if showGlow}
    <div class="art-backdrop-glow"></div>
  {/if}
  <div class="art-backdrop-vignette"></div>
</div>
<div class="art-grain" aria-hidden="true"></div>

<style>
  .art-backdrop {
    position: absolute;
    inset: 0;
    z-index: var(--z-base);
    overflow: hidden;
    pointer-events: none;
    background: var(--bg);
  }

  .art-backdrop-img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    filter: blur(16px) saturate(1.35) brightness(0.48) contrast(1.06);
    transform: scale(1.06);
  }

  .art-backdrop-glow {
    position: absolute;
    inset: 0;
    background:
      radial-gradient(
        ellipse 70% 55% at 50% 38%,
        color-mix(in srgb, var(--accent) 18%, transparent) 0%,
        transparent 65%
      ),
      radial-gradient(ellipse 80% 50% at 50% 110%, rgba(0, 0, 0, 0.75) 0%, transparent 60%);
    opacity: 0.22;
    mix-blend-mode: screen;
  }

  .art-backdrop-vignette {
    position: absolute;
    inset: 0;
    background:
      linear-gradient(to bottom, rgba(0, 0, 0, 0.18) 0%, transparent 28%, rgba(0, 0, 0, 0.4) 100%),
      radial-gradient(
        ellipse 72% 62% at 50% 46%,
        transparent 0%,
        rgba(14, 14, 16, 0.38) 68%,
        rgba(14, 14, 16, 0.84) 100%
      );
  }

  .art-grain {
    position: absolute;
    inset: 0;
    z-index: var(--z-raised);
    pointer-events: none;
    opacity: 0.04;
    background-image: url("data:image/svg+xml,%3Csvg viewBox='0 0 256 256' xmlns='http://www.w3.org/2000/svg'%3E%3Cfilter id='n'%3E%3CfeTurbulence type='fractalNoise' baseFrequency='0.85' numOctaves='4' stitchTiles='stitch'/%3E%3C/filter%3E%3Crect width='100%25' height='100%25' filter='url(%23n)'/%3E%3C/svg%3E");
    background-repeat: repeat;
    background-size: 180px;
  }
</style>
