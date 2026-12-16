<script lang="ts">
  import { Clock } from "lucide-svelte";
  import { t } from "@lib/i18n";
</script>

<div class="tbl-head">
  <span class="h-num">#</span>
  <span class="h-cover"></span>
  <span class="h-title">{t("common.titleLabel")}</span>
  <span class="h-artist">{t("common.artistLabel")}</span>
  <span class="h-dur"><Clock size={13} stroke-width={1.5} /></span>
</div>
