<script lang="ts">
  import { onMount } from "svelte";
  import { RefreshCw } from "lucide-svelte";
  import { t } from "@lib/i18n";
  import { vynl } from "@lib/api/vynl";
  import { toasts } from "@lib/ui/notch";
  import { setNotchProgress, clearNotchProgress } from "@lib/ui/notchProgress";
  import { refreshLibrary } from "@state/library.svelte";
  import { refreshPlaylists } from "@state/playlists.svelte";
  import { getCurrentSettings, patchSettings } from "@state/settings.svelte";
  import Button from "@components/Button.svelte";
  import Switch from "@components/Switch.svelte";
  import type { ExportSummary } from "@lib/api/types";

  let exporting = $state(false);
  let importing = $state(false);
  let loadingLibrary = $state(false);
  let lastExport = $state<ExportSummary | null>(null);
  let trackCount = $state<number | null>(null);
  let libraryError = $state<string | null>(null);

  const exportHint = $derived.by(() => {
    if (libraryError) return libraryError;
    if (trackCount === null) return t("common.loading");
    if (trackCount === 0) return t("backup.nothingToExport");
    return t("backup.exportHint");
  });

  const lastExportLine = $derived.by(() => {
    if (!lastExport) return "";
    if (lastExport.playlistCount > 0) {
      return t("backup.lastExportPlaylists", {
        tracks: lastExport.trackCount,
        playlists: lastExport.playlistCount,
        bytes: fmtBytes(lastExport.bytes),
      });
    }
    return t("backup.lastExport", {
      tracks: lastExport.trackCount,
      bytes: fmtBytes(lastExport.bytes),
    });
  });

  const autoBackup = $derived(getCurrentSettings().autoBackup);

  function toggleAutoBackup(): void {
    void patchSettings({ autoBackup: !autoBackup });
  }

  async function loadLibrary(): Promise<void> {
    if (loadingLibrary) return;
    loadingLibrary = true;
    libraryError = null;
    trackCount = null;
    try {
      const [tracks] = await Promise.all([vynl.getLibrary(), refreshPlaylists()]);
      trackCount = tracks.length;
    } catch {
      trackCount = 0;
      libraryError = t("backup.libraryLoadFailed");
    } finally {
      loadingLibrary = false;
    }
  }

  onMount(() => {
    void loadLibrary();
  });

  function fmtBytes(bytes: number): string {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  }

  async function runExport(): Promise<void> {
    if (exporting) return;
    exporting = true;
    try {
      const result = await vynl.exportBackup();
      if (!result) return;
      lastExport = result;
      toasts.success(t("backup.saved"), 6000);
    } catch (e) {
      toasts.error(
        t("backup.failed", {
          error: e instanceof Error ? e.message : String(e),
        }),
        6000,
      );
    } finally {
      exporting = false;
    }
  }

  async function runImport(): Promise<void> {
    if (importing) return;
    importing = true;
    setNotchProgress({ active: true, mode: "import", done: 0, total: 0 });
    const off = vynl.onDownloadEvent((e) => {
      if (e.type === "summary" && e.payload.total > 0) {
        setNotchProgress({
          done: Math.min(e.payload.total, e.payload.done + e.payload.skipped + e.payload.failed),
          total: e.payload.total,
        });
      }
    });
    try {
      const result = await vynl.importBackup();
      if (!result) return;
      await Promise.all([loadLibrary(), refreshLibrary(), refreshPlaylists()]);
      toasts.success(
        result.queued > 0
          ? t("backup.restored", { tracks: result.queued })
          : t("backup.restoredPlaylists", { count: result.playlists ?? 0 }),
        6000,
      );
    } catch (e) {
      toasts.error(
        t("backup.restoreFailed", {
          error: e instanceof Error ? e.message : String(e),
        }),
        6000,
      );
    } finally {
      off();
      importing = false;
      clearNotchProgress();
    }
  }
</script>

<div class="panel">
  <div class="head">
    <span class="label mono">{t("backup.title")}</span>
  </div>

  <section class="block">
    <div class="text">
      <div class="block-title">{t("backup.autoTitle")}</div>
      <p class="block-hint">{t("backup.autoHint")}</p>
    </div>
    <div class="action">
      <Switch on={autoBackup} label={t("backup.autoTitle")} onclick={toggleAutoBackup} />
    </div>
  </section>

  <section class="block">
    <div class="text">
      <div class="block-title">{t("backup.exportTitle")}</div>
      <p class="block-hint">{exportHint}</p>
      {#if lastExportLine}
        <p class="last mono">{lastExportLine}</p>
      {/if}
    </div>
    <div class="action">
      {#if libraryError}
        <Button size="md" disabled={loadingLibrary} onclick={() => void loadLibrary()}>
          <RefreshCw size={14} stroke-width={1.6} />
          {t("common.retry")}
        </Button>
      {:else}
        <Button size="md" disabled={exporting} onclick={runExport}>
          {exporting ? t("backup.exporting") : t("backup.export")}
        </Button>
      {/if}
    </div>
  </section>

  <section class="block">
    <div class="text">
      <div class="block-title">{t("backup.restoreTitle")}</div>
      <p class="block-hint">{t("backup.restoreHint")}</p>
    </div>
    <div class="action">
      <Button size="md" disabled={importing} onclick={runImport}>
        {importing ? t("backup.restoring") : t("backup.restore")}
      </Button>
    </div>
  </section>
</div>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    margin-bottom: 18px;
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
    background: var(--surface);
    overflow: hidden;
  }

  .head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 4px 12px;
    padding: 15px 16px 11px;
  }

  .label {
    font-size: 11px;
    color: var(--dim);
    letter-spacing: 0.1em;
  }

  .block {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 14px;
    padding: 16px;
    border-top: 1px solid var(--line);
  }

  .text {
    flex: 1 1 240px;
    min-width: 0;
  }

  .block-title {
    font-size: 13px;
    font-weight: 500;
    color: var(--dim);
  }

  .block-hint {
    margin: 4px 0 0;
    font-size: 11px;
    line-height: 1.55;
    color: var(--faint);
    overflow-wrap: anywhere;
  }

  .last {
    margin: 6px 0 0;
    font-size: 10.5px;
    color: var(--dim);
  }

  .action {
    flex-shrink: 0;
    margin-left: auto;
  }
</style>
