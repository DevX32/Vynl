<script lang="ts">
  import { t } from "@lib/i18n";
  import SettingsPanel from "./SettingsPanel.svelte";
  import BackupPanel from "./BackupPanel.svelte";
  import AboutPanel from "./AboutPanel.svelte";
</script>

<section class="settings-page">
  <div class="head">
    <div class="title display">{t("common.settings")}</div>
  </div>

  <div class="body">
    <SettingsPanel />
    <BackupPanel />
    <AboutPanel />
  </div>
</section>

<style>
  .settings-page {
    height: 100%;
    display: flex;
    flex-direction: column;
  }

  .head {
    flex-shrink: 0;
    padding: 20px 0 6px;
  }

  .title {
    font-size: 34px;
    line-height: 1;
  }

  .body {
    flex: 1;
    min-height: 0;
    padding-top: 16px;
    overflow-x: hidden;
    overflow-y: auto;
    scrollbar-width: none;
  }

  .body::-webkit-scrollbar {
    display: none;
  }
</style>
