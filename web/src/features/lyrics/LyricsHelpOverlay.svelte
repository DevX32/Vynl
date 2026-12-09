<script lang="ts">
  import { t } from "@lib/i18n";

  const rows = [
    { keys: ["Click"], label: t("lyrics.helpClick") },
    { keys: ["Ctrl", "Click"], label: t("lyrics.helpCtrlClick") },
    { keys: ["Right Click"], label: t("lyrics.helpRightClick") },
    { keys: ["Esc"], label: t("common.close") },
  ];
</script>

<div class="list">
  {#each rows as row}
    <div class="row">
      <span class="keys">
        {#each row.keys as part, i (i)}
          {#if i > 0}<span class="plus mono">+</span>{/if}
          <kbd class="key mono">{part}</kbd>
        {/each}
      </span>
      <span class="desc mono">{row.label}</span>
    </div>
  {/each}
</div>

<style>
  .list {
    display: flex;
    flex-direction: column;
    gap: 10px;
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
</style>
