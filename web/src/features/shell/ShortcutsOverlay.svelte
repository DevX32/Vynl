<script lang="ts">
  import { t } from "@lib/i18n";
  import ModalShell from "@components/ModalShell.svelte";
  import {
    SHORTCUT_CATEGORIES,
    bindingParts,
    closeShortcutsOverlay,
    getShortcutActions,
    type KeybindAction,
  } from "@state/shortcuts.svelte";

  const actions = getShortcutActions();

  const categories = SHORTCUT_CATEGORIES.map((key) => ({
    key,
    items: actions.filter((a: KeybindAction) => a.categoryKey === key),
  })).filter((c) => c.items.length > 0);
</script>

<ModalShell
  title={t("shortcuts.title")}
  ariaLabel={t("shortcuts.title")}
  onClose={closeShortcutsOverlay}
  panelClass="shortcuts-panel"
>
  <div class="body">
    {#each categories as cat}
      <div class="cat">
        <div class="cat-label mono">{t(cat.key)}</div>
        {#each cat.items as shortcut (shortcut.id)}
          <div class="row">
            <span class="keys">
              {#each bindingParts(shortcut.binding) as part, i (i)}
                {#if i > 0}<span class="plus mono">+</span>{/if}
                <kbd class="key mono">{part}</kbd>
              {/each}
            </span>
            <span class="desc mono">{t(shortcut.labelKey)}</span>
          </div>
        {/each}
      </div>
    {/each}
  </div>
</ModalShell>

<style>
  :global(.shortcuts-panel) {
    width: min(420px, calc(100vw - 40px));
    max-height: 80vh;
  }

  .body {
    padding: 14px 18px;
    overflow-y: auto;
    scrollbar-width: none;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .body::-webkit-scrollbar {
    display: none;
  }

  .cat {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .cat-label {
    font-size: 10px;
    letter-spacing: 0.1em;
    text-transform: uppercase;
    color: var(--faint);
  }

  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
  }

  .keys {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex-shrink: 0;
  }

  .plus {
    font-size: 10px;
    color: var(--faint);
  }

  .key {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 22px;
    height: 22px;
    padding: 0 6px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--line-strong);
    background: var(--surface);
    color: var(--text);
    font-size: 10px;
    line-height: 1;
    box-shadow: 0 1px 0 rgba(0, 0, 0, 0.25);
  }

  .desc {
    font-size: 11px;
    color: var(--dim);
    text-align: right;
  }

  @media (max-width: 560px) {
    .body {
      padding: 12px 14px;
    }
  }
</style>
