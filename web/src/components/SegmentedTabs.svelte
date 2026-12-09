<script lang="ts">
  type Tab = { value: string; label: string; icon?: any; }

  let {
    tabs,
    value,
    onchange,
    disabled = false,
    ariaLabel,
    stretch = true,
    class: className = "",
  }: {
    tabs: readonly Tab[];
    value: string;
    onchange: (value: string) => void;
    disabled?: boolean;
    ariaLabel?: string;
    stretch?: boolean;
    class?: string;
  } = $props();
</script>

<div class="seg {className}" role="tablist" aria-label={ariaLabel}>
  {#each tabs as tab (tab.value)}
    <button
      class="seg-btn"
      class:active={value === tab.value}
      class:stretch
      role="tab"
      aria-selected={value === tab.value}
      disabled={disabled}
      onclick={() => onchange(tab.value)}
    >
      {#if tab.icon}
        {@const Icon = tab.icon}
        <Icon size={12} stroke-width={1.5} />
      {/if}
      <span>{tab.label}</span>
    </button>
  {/each}
</div>

<style>
  .seg {
    display: flex;
    gap: 4px;
    padding: 4px;
    background: var(--bg);
    border-radius: var(--radius-sm);
    flex-shrink: 0;
  }

  .seg-btn {
    min-width: 0;
    height: 30px;
    padding: 0 12px;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--dim);
    font-size: 11.5px;
    font-weight: 500;
    letter-spacing: 0.02em;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    white-space: nowrap;
    transition:
      color 0.12s,
      background 0.12s;
  }

  .seg-btn.stretch {
    flex: 1;
  }

  .seg-btn:hover:not(:disabled):not(.active) {
    color: var(--text);
  }

  .seg-btn.active {
    background: var(--accent-soft);
    color: var(--accent);
  }

  .seg-btn:disabled {
    opacity: 0.45;
    cursor: default;
  }

  .seg-btn :global(svg) {
    flex-shrink: 0;
  }
</style>
