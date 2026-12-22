<script lang="ts">
  import { arcPath, RIM_MID, RIM_R } from "./mini-player-logic";
  import { t } from "@lib/i18n";

  type Props = {
    seekRatio: number;
    displayTime: number;
    duration: number;
    menuOpen: boolean;
    seeking: boolean;
    onRimDown: (e: PointerEvent) => void;
    onLostPointerCapture: () => void;
    onSeekKeyDown: (e: KeyboardEvent) => void;
  };

  let {
    seekRatio,
    displayTime,
    duration,
    menuOpen,
    seeking,
    onRimDown,
    onLostPointerCapture,
    onSeekKeyDown,
  }: Props = $props();

  const seekRad = $derived(((seekRatio * 360 - 90) * Math.PI) / 180);
  const headX = $derived(RIM_MID + RIM_R * Math.cos(seekRad));
  const headY = $derived(RIM_MID + RIM_R * Math.sin(seekRad));
</script>

<svg
  class="rim"
  class:menu-open={menuOpen}
  viewBox="0 0 240 240"
  shape-rendering="geometricPrecision"
>
  <circle class="rim-track" cx={RIM_MID} cy={RIM_MID} r={RIM_R} />
  {#if seekRatio > 0}
    <path class="rim-fill" d={arcPath(seekRatio)} />
  {/if}
  {#if duration > 0}
    <g class="rim-head" aria-hidden="true" transform={`translate(${headX} ${headY})`}>
      <rect class="rim-glow" x="-6" y="-6" width="12" height="12" rx="4" transform="rotate(45)" />
      <rect
        class="rim-diamond"
        x="-3.5"
        y="-3.5"
        width="7"
        height="7"
        rx="2"
        transform="rotate(45)"
      />
    </g>
  {/if}
  <circle
    class="rim-hit"
    cx={RIM_MID}
    cy={RIM_MID}
    r={RIM_R}
    role="slider"
    aria-label={t("player.seek")}
    aria-valuemin={0}
    aria-valuemax={duration}
    aria-valuenow={duration > 0 ? Math.round(displayTime) : 0}
    aria-disabled={duration <= 0 || menuOpen}
    tabindex={duration > 0 && !menuOpen ? 0 : -1}
    onpointerdown={onRimDown}
    onlostpointercapture={onLostPointerCapture}
    onkeydown={onSeekKeyDown}
  />
</svg>

<style>
  .rim {
    position: absolute;
    inset: 0;
    z-index: 6;
    width: 100%;
    height: 100%;
    pointer-events: none;
    transition: opacity 0.18s ease;
  }

  .rim.menu-open {
    opacity: 0.25;
  }

  .rim.menu-open .rim-hit {
    pointer-events: none;
  }

  .rim-track {
    fill: none;
    stroke: var(--line-strong);
    stroke-width: 2.5;
  }

  .rim-fill {
    fill: none;
    stroke: var(--accent);
    stroke-width: 2.5;
    stroke-linecap: round;
  }

  .rim-head {
    opacity: 0;
    transition: opacity 0.18s ease;
  }

  :global(.mini:hover) .rim-head,
  :global(.mini.seeking) .rim-head {
    opacity: 1;
  }

  .rim.menu-open .rim-head {
    opacity: 0;
  }

  .rim-glow {
    fill: var(--accent);
    opacity: 0.2;
  }

  .rim-diamond {
    fill: var(--accent);
  }

  .rim-hit {
    fill: none;
    stroke: transparent;
    stroke-width: 24;
    pointer-events: stroke;
    cursor: grab;
    outline: none;
  }

  .rim-hit:active {
    cursor: grabbing;
  }
</style>
