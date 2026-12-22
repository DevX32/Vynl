<script lang="ts">
  import { onMount } from "svelte";
  import { patchSettings } from "@state/settings.svelte";
  import { t, tp } from "@lib/i18n";
  import { isCataloguePath } from "@lib/api/catalogue";
  import { vynl } from "@lib/api/vynl";
  import { toasts } from "@lib/ui/notch";
  import { clearResolvedCovers } from "@lib/util/format";
  import { refreshLibrary } from "@state/library.svelte";
  import { refreshPlaylists } from "@state/playlists.svelte";
  import { clearNowPlaying, getCurrentTrack, getIsTrackPlaying } from "@state/now-playing.svelte";
  import { clearMediaCoverCache, toggle } from "@lib/playback/playback.svelte";
  import Button from "@components/Button.svelte";
  import Dialog from "@components/Dialog.svelte";
  import SettingRow from "../SettingRow.svelte";

  let _clearingCache = $state(false);
  let _confirmingClear = $state(false);
  let _downloads = $state<{ files: number; bytes: number } | null>(null);
  let _downloadsLoading = $state(false);
  let _confirmingRemove = $state(false);
  let _removingDownloads = $state(false);
  let _pickingFolder = $state(false);

  let { outputDir = "" }: { outputDir?: string } = $props();

  function errText(e: unknown): string {
    return e instanceof Error ? e.message : String(e);
  }

  function fmtBytes(bytes: number): string {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
    return `${(bytes / (1024 * 1024 * 1024)).toFixed(1)} GB`;
  }

  const downloadsHint = $derived.by(() => {
    if (_downloads === null) return t("settings.downloadedSongsReading");
    if (_downloads.files === 0) return t("settings.downloadedSongsNone");
    return tp("settings.downloadedSongsHint", _downloads.files, {
      size: fmtBytes(_downloads.bytes),
    });
  });

  const canRemoveDownloads = $derived((_downloads?.files ?? 0) > 0 && !_removingDownloads);

  async function refreshDownloads(): Promise<void> {
    if (_downloadsLoading) return;
    _downloadsLoading = true;
    try {
      _downloads = await vynl.downloadsStats();
    } catch (error) {
      console.warn("[settings] failed to read downloads:", error);
      _downloads = null;
    } finally {
      _downloadsLoading = false;
    }
  }

  async function pickMusicFolder(): Promise<void> {
    if (_pickingFolder) return;
    _pickingFolder = true;
    try {
      const picked = await vynl.pickOutputFolder();
      if (picked) {
        await patchSettings({ outputDir: picked });
      }
    } catch (e) {
      console.warn("pick folder failed:", e);
    } finally {
      _pickingFolder = false;
    }
  }

  async function removeDownloads(): Promise<void> {
    _confirmingRemove = false;
    if (_removingDownloads) return;
    _removingDownloads = true;
    try {
      const current = getCurrentTrack();
      const currentIsDownloaded = !!current && !isCataloguePath(current.path);
      const result = await vynl.deleteAllLibraryTracks();
      if (currentIsDownloaded) {
        if (getIsTrackPlaying()) toggle();
        clearNowPlaying();
      }
      await Promise.all([refreshLibrary(), refreshPlaylists(), refreshDownloads()]);
      if (result.failed > 0) {
        toasts.error(tp("common.deletePartial", result.failed, { failed: result.failed }));
      } else {
        toasts.success(
          tp("downloads.removeDownloadedDone", result.deleted, {
            deleted: result.deleted,
          }),
        );
      }
    } catch (error) {
      toasts.error(t("downloads.removeDownloadedFailed", { error: errText(error) }));
    } finally {
      _removingDownloads = false;
    }
  }

  async function clearCache(): Promise<void> {
    _confirmingClear = false;
    if (_clearingCache) return;
    _clearingCache = true;
    try {
      const freed = await vynl.clearStorageCache();
      clearResolvedCovers();
      clearMediaCoverCache();
      const mb = Math.round(freed / (1024 * 1024));
      toasts.success(t("settings.cacheCleared", { mb }));
    } catch (error) {
      toasts.error(t("settings.cacheClearFailed", { error: errText(error) }));
    } finally {
      _clearingCache = false;
    }
  }

  onMount(() => {
    void refreshDownloads();
  });
</script>

<div class="group">
  <div class="group-head">
    <span class="label mono">{t("settings.groupStorage")}</span>
  </div>
  <div class="rows">
    <SettingRow label={t("settings.musicFolder")} hint={outputDir || t("settings.musicFolderHint")}>
      {#snippet control()}
        <Button size="sm" disabled={_pickingFolder} onclick={() => void pickMusicFolder()}>
          {t("settings.changeFolder")}
        </Button>
      {/snippet}
    </SettingRow>
    <SettingRow label={t("settings.downloadedSongs")} hint={downloadsHint}>
      {#snippet control()}
        <Button size="sm" disabled={!canRemoveDownloads} onclick={() => (_confirmingRemove = true)}>
          {_removingDownloads ? t("downloads.removing") : t("common.delete")}
        </Button>
      {/snippet}
    </SettingRow>

    <SettingRow label={t("settings.clearCache")} hint={t("settings.clearCacheHint")}>
      {#snippet control()}
        <Button size="sm" disabled={_clearingCache} onclick={() => (_confirmingClear = true)}>
          {_clearingCache ? t("settings.cacheClearing") : t("common.clear")}
        </Button>
      {/snippet}
    </SettingRow>
  </div>
</div>

<Dialog
  open={_confirmingClear}
  title={t("settings.clearCacheTitle")}
  description={t("settings.clearCacheBody")}
  confirmLabel={t("common.clear")}
  danger
  onConfirm={() => void clearCache()}
  onClose={() => (_confirmingClear = false)}
/>

<Dialog
  open={_confirmingRemove}
  title={t("downloads.removeAllTitle")}
  description={t("downloads.removeAllBody")}
  confirmLabel={t("downloads.removeAllConfirm")}
  danger
  onConfirm={() => void removeDownloads()}
  onClose={() => (_confirmingRemove = false)}
/>

<style>
  .group-head {
    padding: 14px 16px 0;
    display: flex;
    align-items: center;
  }
  .rows > :global(.row + .row) {
    border-top: 1px solid var(--line);
  }
  .label {
    font-size: 11px;
    color: var(--dim);
    letter-spacing: 0.1em;
  }
</style>

