<script lang="ts">
  import { isInstrumental, type LyricLine } from "@state/lyrics.svelte";
  import KaraokeWords from "../KaraokeWords.svelte";

  let {
    lineEls = $bindable<HTMLElement[]>([]),
    lines,
    activeIndex,
    synced,
    showRomanization,
    showTranslation,
    selected,
    onLineClick,
    onLineContextMenu,
  }: {
    lineEls?: HTMLElement[];
    lines: LyricLine[];
    activeIndex: number;
    synced: boolean;
    showRomanization: boolean;
    showTranslation: boolean;
    selected: number[];
    onLineClick: (e: MouseEvent, i: number) => void;
    onLineContextMenu: (e: MouseEvent, i: number) => void;
  } = $props();
</script>

{#each lines as line, i (i)}
  {@const active = i === activeIndex}
  {@const instrumental = isInstrumental(line.text)}
  {@const hidden = instrumental && !active}
  <button
    type="button"
    data-line={i}
    class="line"
    class:active
    class:before={synced && activeIndex >= 0 && i < activeIndex}
    class:selected={selected.includes(i)}
    class:bg={!!line.bg}
    class:hidden-line={hidden}
    inert={hidden}
    bind:this={lineEls[i]}
    onclick={(e) => onLineClick(e, i)}
    oncontextmenu={(e) => onLineContextMenu(e, i)}
  >
    <span class="line-inner">
      {#if instrumental}
        <span class="dots" aria-hidden="true">
          <span></span><span></span><span></span>
        </span>
      {:else if active && line.words?.length}
        <KaraokeWords words={line.words} lineEnd={line.end} />
      {:else}
        <span class="text">{line.text || "\u00A0"}</span>
      {/if}
      {#if showRomanization && line.roman}
        <span class="roman" class:open={active}>
          <span class="roman-text">{line.roman}</span>
        </span>
      {/if}
      {#if showTranslation && line.translation}
        <span class="roman trans open">
          <span class="roman-text">{line.translation}</span>
        </span>
      {/if}
    </span>
  </button>
{/each}

<style>
  .line {
    width: 100%;
    max-width: 760px;
    margin: 0 auto 18px;
    padding: 0 16px;
    border: none;
    background: none;
    color: var(--faint);
    text-align: center;
    font-family: var(--font-lyrics);
    font-size: 26px;
    line-height: 1.9;
    font-weight: 500;
    cursor: pointer;
    display: grid;
    grid-template-rows: 1fr;
    transform-origin: center;
    transition:
      grid-template-rows 0.32s cubic-bezier(0.22, 1, 0.36, 1),
      margin 0.32s cubic-bezier(0.22, 1, 0.36, 1),
      transform 0.45s cubic-bezier(0.22, 1, 0.36, 1),
      color 0.35s,
      opacity 0.3s;
  }
  .line:last-child {
    margin-bottom: 0;
  }
  .line-inner {
    display: block;
    min-height: 0;
    overflow: hidden;
    padding: 10px 0;
    text-wrap: pretty;
  }
  .line.active {
    color: var(--text);
    font-weight: 600;
    transform: scale(1.12);
    will-change: transform;
  }
  .line.before {
    color: color-mix(in srgb, var(--dim) 62%, var(--bg));
    transform: scale(0.985);
  }
  .line.selected {
    color: var(--accent);
  }
  .line.bg {
    font-size: 20px;
  }
  .line.hidden-line {
    grid-template-rows: 0fr;
    margin-bottom: 0;
    opacity: 0;
    pointer-events: none;
  }

  .roman {
    display: grid;
    grid-template-rows: 0fr;
    opacity: 0;
    margin-top: 0;
    transition:
      grid-template-rows 0.3s,
      opacity 0.3s,
      margin 0.3s;
  }
  .roman.open {
    grid-template-rows: 1fr;
    opacity: 1;
    margin-top: 6px;
  }
  .roman-text {
    display: block;
    min-height: 0;
    overflow: hidden;
    font-size: 14px;
    line-height: 1.4;
    color: color-mix(in srgb, var(--dim) 70%, var(--bg));
    text-wrap: pretty;
  }

  .dots {
    display: inline-flex;
    gap: 10px;
    align-items: center;
  }
  .dots span {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: currentColor;
    opacity: 0.45;
    animation: dot 1.4s cubic-bezier(0.45, 0, 0.55, 1) infinite;
  }
  .dots span:nth-child(2) {
    animation-delay: 0.2s;
  }
  .dots span:nth-child(3) {
    animation-delay: 0.4s;
  }
  .line.hidden-line .dots span {
    animation-play-state: paused;
  }
  @keyframes dot {
    0%,
    100% {
      transform: translateY(4px) scale(0.85);
      opacity: 0.35;
    }
    50% {
      transform: translateY(-4px) scale(1.05);
      opacity: 1;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .dots span {
      animation: none;
    }
    .line,
    .roman {
      transition: none;
    }
  }
</style>
