<script lang="ts">
  import { t } from "@lib/i18n";
</script>

<div class="help-items">
  <div class="help-item">
    <span class="help-key mono">{t("lyrics.helpKeyClick")}</span>
    {t("lyrics.helpClick")}
  </div>
  <div class="help-item">
    <span class="help-key mono">{t("lyrics.helpKeyCtrlClick")}</span>
    {t("lyrics.helpCtrlClick")}
  </div>
  <div class="help-item">
    <span class="help-key mono">{t("lyrics.helpKeyRightClick")}</span>
    {t("lyrics.helpRightClick")}
  </div>
  <div class="help-item">
    <span class="help-key mono">{t("common.esc")}</span>
    {t("common.esc")}
  </div>
</div>

<style>
  .help-items {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .help-item {
    display: flex;
    align-items: center;
    gap: 12px;
    font-size: 12px;
    color: var(--dim);
  }
  .help-key {
    min-width: 92px;
    padding: 3px 8px;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
    background: var(--bg-raise);
    font-size: 10px;
    letter-spacing: 0.06em;
    color: var(--text);
    text-align: center;
  }
</style>
