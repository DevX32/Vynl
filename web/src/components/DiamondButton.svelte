<script lang="ts">
  import type { Snippet } from "svelte";

  let {
    label,
    onclick,
    disabled = false,
    active = false,
    class: className = "",
    children,
  }: {
    label: string;
    onclick?: () => void;
    disabled?: boolean;
    active?: boolean;
    class?: string;
    children: Snippet;
  } = $props();
</script>

<button
  class="diamond-btn {className}"
  class:active
  {disabled}
  aria-label={label}
  onclick={() => onclick?.()}
>
  {@render children()}
</button>

<style>
  .diamond-btn {
    width: 28px;
    height: 28px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: none;
    border: 1px solid transparent;
    color: var(--faint);
    padding: 0;
    border-radius: 6px;
    cursor: pointer;
    transform: rotate(45deg);
    transition:
      color 0.15s,
      background 0.15s,
      border-color 0.15s;
  }
  .diamond-btn :global(svg) {
    transform: rotate(-45deg);
  }
  .diamond-btn:hover {
    color: var(--text);
    background: var(--hover-surface);
    border-color: var(--hover-border);
  }
  .diamond-btn.active {
    color: var(--accent);
    border-color: color-mix(in srgb, var(--accent) 55%, transparent);
    background: color-mix(in srgb, var(--accent) 20%, transparent);
  }
  .diamond-btn:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .diamond-btn:disabled:hover {
    color: var(--faint);
    background: none;
    border-color: transparent;
  }
  @media (prefers-reduced-motion: reduce) {
    .diamond-btn {
      transition: none !important;
    }
  }
</style>
