<script lang="ts">
  import { Copy, X } from "lucide-svelte";
  import { cubicOut } from "svelte/easing";
  import { fly } from "svelte/transition";
  import { t } from "@lib/i18n";
  import type { LyricLine } from "@state/lyrics.svelte";

  let {
    selected,
    lines,
    onCopy,
    onClear,
  }: {
    selected: number[];
    lines: LyricLine[];
    onCopy: () => void;
    onClear: () => void;
  } = $props();
</script>

<div class="selection" transition:fly={{ y: 8, duration: 140, easing: cubicOut }}>
  <span class="selection-count mono">
    {t("lyrics.nLines", {
      n: selected.length,
      unit: selected.length === 1 ? t("lyrics.line") : t("lyrics.lines"),
      c: selected.reduce((n, i) => n + (lines[i]?.text?.length ?? 0), 0),
    })}
  </span>
  <button class="sel-btn" onclick={onCopy} aria-label={t("lyrics.copySelected")}>
    <Copy size={13} stroke-width={1.5} />
  </button>
  <button class="sel-btn" onclick={onClear} aria-label={t("lyrics.clearSelection")}>
    <X size={13} stroke-width={1.5} />
  </button>
</div>

<style>
  .selection {
    position: absolute;
    left: 50%;
    bottom: 12px;
    transform: translateX(-50%);
    z-index: 30;
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 5px 6px 5px 14px;
    background: var(--surface);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
  }
  .selection-count {
    font-size: 10px;
    color: var(--dim);
    letter-spacing: 0.05em;
    padding-right: 6px;
  }
  .sel-btn {
    border: none;
    background: none;
    color: var(--faint);
    padding: 5px;
    cursor: pointer;
    transition: color 0.15s;
  }
  .sel-btn:hover {
    color: var(--accent);
  }

  @media (prefers-reduced-motion: reduce) {
    .sel-btn {
      transition: none !important;
      animation: none !important;
    }
  }
</style>
