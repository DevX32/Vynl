<script lang="ts">
  import { onMount } from "svelte";
  import { RefreshCw } from "lucide-svelte";
  import { t } from "@lib/i18n";
  import { vynl } from "@lib/api/vynl";
  import { toasts } from "@lib/ui/notch";
  import { setNotchProgress, clearNotchProgress } from "@lib/ui/notchProgress";
  import { refreshLibrary } from "@state/library.svelte";
  import { refreshPlaylists } from "@state/playlists.svelte";
  import { reloadSettings, getCurrentSettings, patchSettings } from "@state/settings.svelte";
  import { flushTasteSaves, reloadTaste } from "@state/taste.svelte";
  import Button from "@components/Button.svelte";
  import Switch from "@components/Switch.svelte";
  import Select from "@components/Select.svelte";
  import type { BackupPreview, BackupStatus, ExportSummary, RestoreOptions } from "@lib/api/types";

  let exporting = $state(false);
  let importing = $state(false);
  let loadingLibrary = $state(false);
  let lastExport = $state<ExportSummary | null>(null);
  let trackCount = $state<number | null>(null);
  let libraryError = $state<string | null>(null);
  let status = $state<BackupStatus | null>(null);
  let preview = $state<BackupPreview | null>(null);
  let restoreOpts = $state<RestoreOptions>({
    settings: true,
    playlists: true,
    tracks: true,
    stats: true,
    taste: true,
  });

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
  const backupKeep = $derived(getCurrentSettings().backupKeep);
  const backupIntervalHours = $derived(getCurrentSettings().backupIntervalHours);

  function toggleAutoBackup(): void {
    void patchSettings({ autoBackup: !autoBackup });
  }
  function setKeep(n: number): void {
    void patchSettings({ backupKeep: Math.max(1, Math.min(50, n)) });
  }
  function setInterval(hours: number): void {
    void patchSettings({ backupIntervalHours: Math.max(1, Math.min(720, hours)) });
  }
  async function pickBackupFolder(): Promise<void> {
    try {
      const dir = await vynl.pickBackupFolder();
      if (dir) {
        await patchSettings({ backupDir: dir });
        await loadStatus();
      }
    } catch (e) {
      toasts.error(t("backup.failed", { error: e instanceof Error ? e.message : String(e) }), 6000);
    }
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
  async function loadStatus(): Promise<void> {
    try {
      status = await vynl.getBackupStatus();
    } catch {
      /* ignore */
    }
  }
  onMount(() => {
    void loadLibrary();
    void loadStatus();
  });

  function fmtBytes(bytes: number): string {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  }
  function fmtDate(ms: number | null | undefined): string {
    if (!ms) return t("backup.never");
    try {
      return new Date(ms).toLocaleString();
    } catch {
      return t("backup.never");
    }
  }

  async function runExport(): Promise<void> {
    if (exporting) return;
    exporting = true;
    try {
      const result = await vynl.exportBackup();
      if (!result) return;
      lastExport = result;
      toasts.success(t("backup.saved"), 6000);
      await loadStatus();
    } catch (e) {
      toasts.error(t("backup.failed", { error: e instanceof Error ? e.message : String(e) }), 6000);
    } finally {
      exporting = false;
    }
  }

  async function runInspect(): Promise<void> {
    if (importing) return;
    try {
      const p = await vynl.inspectBackup();
      if (!p) return;
      preview = p;
      restoreOpts = {
        settings: p.hasSettings,
        playlists: true,
        tracks: true,
        stats: p.hasStats,
        taste: p.hasTaste,
      };
    } catch (e) {
      toasts.error(
        t("backup.restoreFailed", { error: e instanceof Error ? e.message : String(e) }),
        6000,
      );
    }
  }

  async function runRestore(): Promise<void> {
    if (!preview || importing) return;
    importing = true;
    setNotchProgress({ active: true, mode: "import", done: 0, total: 0 });
    const options = { ...restoreOpts };
    const off = vynl.onDownloadEvent((e) => {
      if (e.type === "summary" && e.payload.total > 0) {
        setNotchProgress({
          done: Math.min(e.payload.total, e.payload.done + e.payload.skipped + e.payload.failed),
          total: e.payload.total,
        });
      }
    });
    try {
      if (options.taste) await flushTasteSaves();
      const result = await vynl.restoreBackup(preview.path, options);
      if (result.stats && options.stats) {
        try {
          localStorage.setItem("vynl.stats.v1", JSON.stringify(result.stats));
        } catch {}
        try {
          await vynl.statsSave(result.stats);
        } catch {}
      }
      preview = null;
      await Promise.all([
        loadLibrary(),
        refreshLibrary(),
        refreshPlaylists(),
        loadStatus(),
        ...(options.settings ? [reloadSettings()] : []),
        ...(options.taste ? [reloadTaste()] : []),
      ]);
      toasts.success(
        result.queued > 0
          ? t("backup.restored", { tracks: result.queued })
          : t("backup.restoredPlaylists", { count: result.playlists ?? 0 }),
        6000,
      );
    } catch (e) {
      toasts.error(
        t("backup.restoreFailed", { error: e instanceof Error ? e.message : String(e) }),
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
  <div class="head"><span class="label mono">{t("backup.title")}</span></div>

  <section class="block">
    <div class="text">
      <div class="block-title">{t("backup.autoTitle")}</div>
      <p class="block-hint">{t("backup.autoHint")}</p>
      <p class="last mono">
        {t("backup.lastAuto")}: {status?.lastAutoPath
          ? fmtDate(status.lastAutoAt)
          : t("backup.never")}{status?.lastAutoBytes ? ` ⌁ ${fmtBytes(status.lastAutoBytes)}` : ""}
      </p>
      {#if status?.dir}
        <div class="folder-row">
          <p class="last mono folder-path">{t("backup.folder")}: {status.dir}</p>
          <div class="folder-actions">
            <button class="link-btn mono" type="button" onclick={pickBackupFolder}>
              {t("backup.changeFolder")}
            </button>
          </div>
        </div>
      {/if}
      <div class="controls">
        <div class="ctrl">
          <span class="ctrl-label mono">{t("backup.keep")}</span>
          <Select
            size="sm"
            value={String(backupKeep)}
            options={[3, 5, 7, 10, 14, 30].map((n) => ({ value: String(n), label: String(n) }))}
            onchange={(v) => setKeep(Number(v))}
          />
        </div>
        <div class="ctrl">
          <span class="ctrl-label mono">{t("backup.every")}</span>
          <Select
            size="sm"
            value={String(backupIntervalHours)}
            options={[
              { value: "6", label: t("backup.every6h") },
              { value: "24", label: t("backup.daily") },
              { value: "168", label: t("backup.weekly") },
            ]}
            onchange={(v) => setInterval(Number(v))}
          />
        </div>
      </div>
    </div>
    <div class="action col">
      <Switch on={autoBackup} label={t("backup.autoTitle")} onclick={toggleAutoBackup} />
    </div>
  </section>

  <section class="block">
    <div class="text">
      <div class="block-title">{t("backup.exportTitle")}</div>
      <p class="block-hint">{exportHint}</p>
      {#if lastExportLine}<p class="last mono">{lastExportLine}</p>{/if}
    </div>
    <div class="action">
      {#if libraryError}
        <Button size="md" disabled={loadingLibrary} onclick={() => void loadLibrary()}>
          <RefreshCw size={14} stroke-width={1.6} />{t("common.retry")}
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
      <Button size="md" disabled={importing} onclick={runInspect}>
        {importing ? t("backup.restoring") : t("backup.restore")}
      </Button>
    </div>
  </section>

  {#if preview}
    <section class="block preview-block">
      <div class="text">
        <div class="block-title">{t("backup.previewTitle")}</div>
        <p class="block-hint">{t("backup.previewHint")}</p>
        <div class="meta mono">
          <div>{t("backup.exportedAt")}: {fmtDate(preview.exportedAt)}</div>
          <div>
            {t("backup.tracks")}: {preview.trackCount} ⌁ {t("backup.playlists")}: {preview.playlistCount}
          </div>
          <div>{t("backup.appVersion")}: {preview.appVersion}</div>
        </div>
        <div class="opts">
          <label class="opt">
            <input
              type="checkbox"
              bind:checked={restoreOpts.settings}
              disabled={!preview.hasSettings}
            /> <span>{t("backup.restoreSettings")}</span>
          </label>
          <label class="opt">
            <input type="checkbox" bind:checked={restoreOpts.playlists} />
            <span>{t("backup.restorePlaylists")}</span>
          </label>
          <label class="opt">
            <input type="checkbox" bind:checked={restoreOpts.tracks} />
            <span>{t("backup.restoreTracks")}</span>
          </label>
          <label class="opt">
            <input type="checkbox" bind:checked={restoreOpts.stats} disabled={!preview.hasStats} />
            <span>{t("backup.restoreStats")}</span>
          </label>
          <label class="opt">
            <input type="checkbox" bind:checked={restoreOpts.taste} disabled={!preview.hasTaste} />
            <span>{t("backup.restoreTaste")}</span>
          </label>
        </div>
        <div class="preview-actions">
          <Button size="md" disabled={importing} onclick={() => (preview = null)}>
            {t("common.cancel")}
          </Button>
          <Button size="md" disabled={importing} onclick={runRestore}>
            {importing ? t("backup.restoring") : t("backup.restoreConfirm")}
          </Button>
        </div>
      </div>
    </section>
  {/if}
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
    align-items: flex-start;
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
    overflow-wrap: anywhere;
  }
  .action {
    flex-shrink: 0;
    margin-left: auto;
  }
  .action.col {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 10px;
  }
  .controls {
    display: flex;
    gap: 12px;
    flex-wrap: wrap;
    margin-top: 10px;
  }
  .ctrl {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 11px;
    color: var(--dim);
  }
  .ctrl-label {
    font-size: 10px;
    color: var(--faint);
    letter-spacing: 0.06em;
  }
  .preview-block {
    background: color-mix(in srgb, var(--surface) 92%, var(--accent, #8685ef) 8%);
  }
  .meta {
    margin-top: 8px;
    font-size: 11px;
    color: var(--dim);
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .opts {
    margin-top: 10px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .opt {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    color: var(--fg);
  }
  .opt input {
    accent-color: var(--accent, #8685ef);
  }
  .preview-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 12px;
  }
  .folder-row {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    margin-top: 6px;
    flex-wrap: wrap;
  }
  .folder-path {
    margin: 0;
  }
  .folder-actions {
    display: flex;
    gap: 10px;
  }
  .link-btn {
    background: none;
    border: none;
    padding: 0;
    color: var(--dim);
    font-size: 10.5px;
    cursor: pointer;
    text-decoration: underline;
    text-underline-offset: 2px;
  }
  .link-btn:hover {
    color: var(--fg);
  }
</style>
