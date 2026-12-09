<script lang="ts">
  import { t } from "@lib/i18n";
  import type { LyricsResult } from "@lib/api/types";
  import { lyricsKindOf, setLyricsManual, toLyricLines } from "@state/lyrics.svelte";
  import Button from "@components/Button.svelte";

  let { onClose }: { onClose: () => void } = $props();

  let text = $state("");

  function apply(): void {
    const value = text.trim();
    if (!value) return;
    const result: LyricsResult = {
      kind: lyricsKindOf(value),
      text: value,
      source: "local",
    };
    setLyricsManual(result, toLyricLines(result));
    onClose();
  }
</script>

<textarea
  class="paste-input mono"
  bind:value={text}
  placeholder={t("lyrics.pastePlaceholder")}
  rows={12}></textarea>
<div class="actions">
  <Button variant="ghost" onclick={onClose}>{t("common.cancel")}</Button>
  <Button variant="primary" onclick={apply} disabled={!text.trim()}>
    {t("lyrics.apply")}
  </Button>
</div>

<style>
  .paste-input {
    width: 100%;
    min-height: 160px;
    resize: vertical;
    padding: 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--line-strong);
    background: var(--bg-raise);
    color: var(--text);
    font-size: 11px;
    line-height: 1.5;
    outline: none;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
