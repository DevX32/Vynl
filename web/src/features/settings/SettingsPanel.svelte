<script lang="ts">
  import { onMount } from "svelte";
  import { LOCALES, getLocale, setLocale, t, tp } from "@lib/i18n";
  import { isCataloguePath } from "@lib/api/catalogue";
  import ColorPicker from "@components/ColorPicker.svelte";
  import ThemePicker from "@components/ThemePicker.svelte";
  import Button from "@components/Button.svelte";
  import Switch from "@components/Switch.svelte";
  import Dialog from "@components/Dialog.svelte";
  import { getCurrentSettings, patchSettings } from "@state/settings.svelte";
  import { ACCENT_PRESETS, applyAccentColor } from "@lib/util/color";
  import { vynl } from "@lib/api/vynl";
  import { toasts } from "@lib/ui/notch";
  import { refreshLibrary } from "@state/library.svelte";
  import { refreshPlaylists } from "@state/playlists.svelte";
  import MobileSyncSettings from "./MobileSyncSettings.svelte";
  import SettingRow from "./SettingRow.svelte";
  import TasteSettings from "./TasteSettings.svelte";
  import Equalizer from "./Equalizer.svelte";
  import CrossfadeControl from "./CrossfadeControl.svelte";
  import { SPEED_STEPS, SLEEP_STEPS, formatSpeed } from "@lib/playback/playback";
  import {
    getPlaybackSpeed,
    setPlaybackSpeed,
    getReplayGain,
    setReplayGain,
  } from "@state/player.svelte";
  import {
    cancelSleepTimer,
    getSleepMinutes,
    getSleepMode,
    sleepAtEndOfTrack,
    startSleepTimer,
  } from "@state/sleep-timer.svelte";
  import { clearNowPlaying, getCurrentTrack, getIsTrackPlaying } from "@state/now-playing.svelte";
  import { clearMediaCoverCache, toggle } from "@lib/playback/playback.svelte";
  import { clearResolvedCovers } from "@lib/util/format";

  const settings = $derived(getCurrentSettings());

  const playbackSpeed = $derived(getPlaybackSpeed());
  const replayGain = $derived(getReplayGain());
  const sleepMode = $derived(getSleepMode());
  const sleepMinutes = $derived(getSleepMinutes());

  let _clearingCache = $state(false);
  let _confirmingClear = $state(false);
  let _downloads = $state<{ files: number; bytes: number } | null>(null);
  let _downloadsLoading = $state(false);
  let _confirmingRemove = $state(false);
  let _removingDownloads = $state(false);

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
    try {
      const picked = await vynl.pickOutputFolder();
      if (picked) await patchSettings({ outputDir: picked });
    } catch (e) {
      console.warn("pick folder failed:", e);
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

  onMount(() => {
    void refreshDownloads();
  });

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
</script>

<div class="panel">
  <div class="group">
    <div class="group-head first">
      <span class="label mono">{t("settings.groupGeneral")}</span>
    </div>
    <div class="rows">
      <TasteSettings />
      <MobileSyncSettings />
    </div>
  </div>

  <div class="group">
    <div class="group-head">
      <span class="label mono">{t("settings.groupAppearance")}</span>
    </div>
    <div class="section flush">
      <div class="label mono">{t("settings.theme")}</div>
      <ThemePicker
        value={settings.theme}
        accent={settings.accentColor}
        label={t("settings.themePicker")}
        onchange={(id) => void patchSettings({ theme: id })}
      />
      <div class="hint mono">{t("settings.themeHint")}</div>
    </div>

    <div class="section flush divider accent-section">
      <div class="label-row">
        <div class="label mono">{t("settings.accentColor")}</div>
      </div>
      <div class="label-toggle">
        <span class="label mono">{t("settings.dynamicAccent")}</span>
        <Switch
          on={settings.dynamicAccent}
          label={t("settings.dynamicAccentToggle")}
          onclick={() => void patchSettings({ dynamicAccent: !settings.dynamicAccent })}
        />
      </div>
      <ColorPicker
        value={settings.accentColor}
        presets={ACCENT_PRESETS}
        label={t("settings.accentColorCustom")}
        disabled={settings.dynamicAccent}
        onpreview={(hex) => applyAccentColor(hex, false, false)}
        onchange={(hex) => void patchSettings({ accentColor: hex })}
      />
      <div class="hint mono">
        {settings.dynamicAccent ? t("settings.dynamicAccentHint") : t("settings.accentColorHint")}
      </div>
    </div>

    <div class="section flush divider">
      <div class="label mono">{t("settings.language")}</div>
      <div class="chips">
        {#each LOCALES as locale (locale.id)}
          <Button
            size="sm"
            selected={getLocale() === locale.id}
            onclick={() => setLocale(locale.id)}
          >
            {locale.label}
          </Button>
        {/each}
      </div>
      <div class="hint mono">{t("settings.languageHint")}</div>
    </div>
  </div>

  <div class="group">
    <div class="group-head">
      <span class="label mono">{t("common.equalizer")}</span>
    </div>
    <div class="section flush">
      <Equalizer />
      <CrossfadeControl />
    </div>
  </div>

  <div class="group">
    <div class="section flush">
      <div class="label mono">{t("player.playbackSpeed")}</div>
      <div class="chips">
        {#each SPEED_STEPS as step (step)}
          <Button
            size="sm"
            selected={step === playbackSpeed}
            onclick={() => setPlaybackSpeed(step)}
          >
            {formatSpeed(step)}
          </Button>
        {/each}
      </div>
      <div class="hint mono">{t("player.playbackSpeedHint")}</div>
    </div>

    <div class="divider"></div>
    <div class="rows">
      <SettingRow label={t("player.replayGain")} hint={t("player.replayGainHint")}>
        {#snippet control()}
          <Switch
            on={replayGain}
            label={t("player.replayGainToggle")}
            onclick={() => setReplayGain(!replayGain)}
          />
        {/snippet}
      </SettingRow>
    </div>

    <div class="section flush divider">
      <div class="label mono">{t("player.sleepTimer")}</div>
      <div class="hint mono">{t("player.sleepTimerHint")}</div>
      <div class="chips">
        <Button size="sm" selected={sleepMode === "off"} onclick={cancelSleepTimer}>
          {t("common.off")}
        </Button>
        {#each SLEEP_STEPS as minutes (minutes)}
          <Button
            size="sm"
            selected={sleepMode === "time" && sleepMinutes === minutes}
            onclick={() => startSleepTimer(minutes)}
          >
            {t("player.sleepMinutes", { n: minutes })}
          </Button>
        {/each}
        <Button size="sm" selected={sleepMode === "end"} onclick={sleepAtEndOfTrack}>
          {t("player.sleepEndOfTrack")}
        </Button>
      </div>
    </div>
  </div>

  <div class="group">
    <div class="group-head">
      <span class="label mono">{t("common.downloads")}</span>
    </div>
    <div class="rows">
      <SettingRow label={t("settings.overwrite")} hint={t("settings.overwriteHint")}>
        {#snippet control()}
          <Switch
            on={settings.overwrite}
            label={t("settings.overwriteToggle")}
            onclick={() => void patchSettings({ overwrite: !settings.overwrite })}
          />
        {/snippet}
      </SettingRow>
    </div>
  </div>

  <div class="group">
    <div class="group-head">
      <span class="label mono">{t("settings.groupSystem")}</span>
    </div>
    <div class="rows">
      <SettingRow label={t("settings.minimizeToTray")} hint={t("settings.minimizeToTrayHint")}>
        {#snippet control()}
          <Switch
            on={settings.minimizeToTray}
            label={t("settings.minimizeToTrayToggle")}
            onclick={() => void patchSettings({ minimizeToTray: !settings.minimizeToTray })}
          />
        {/snippet}
      </SettingRow>

      <SettingRow
        label={t("settings.hardwareAcceleration")}
        hint={t("settings.hardwareAccelerationHint")}
      >
        {#snippet control()}
          <Switch
            on={settings.hardwareAcceleration}
            label={t("settings.hardwareAccelerationToggle")}
            onclick={() =>
              void patchSettings({
                hardwareAcceleration: !settings.hardwareAcceleration,
              })}
          />
        {/snippet}
      </SettingRow>

      <SettingRow label={t("settings.launchAtStartup")} hint={t("settings.launchAtStartupHint")}>
        {#snippet control()}
          <Switch
            on={settings.launchAtStartup}
            label={t("settings.launchAtStartupToggle")}
            onclick={() =>
              void patchSettings({
                launchAtStartup: !settings.launchAtStartup,
              })}
          />
        {/snippet}
      </SettingRow>
    </div>
  </div>

  <div class="group">
    <div class="group-head">
      <span class="label mono">{t("settings.groupIntegrations")}</span>
    </div>
    <div class="rows">
      <SettingRow label={t("settings.discord")} hint={t("settings.discordHint")}>
        {#snippet control()}
          <Switch
            on={settings.discordRpc}
            label={t("settings.discordToggle")}
            onclick={() => void patchSettings({ discordRpc: !settings.discordRpc })}
          />
        {/snippet}
      </SettingRow>

      <SettingRow label={t("settings.globalMediaKeys")} hint={t("settings.globalMediaKeysHint")}>
        {#snippet control()}
          <Switch
            on={settings.globalMediaKeys}
            label={t("settings.globalMediaKeysToggle")}
            onclick={() =>
              void patchSettings({
                globalMediaKeys: !settings.globalMediaKeys,
              })}
          />
        {/snippet}
      </SettingRow>
    </div>
  </div>
  <div class="group">
    <div class="group-head">
      <span class="label mono">{t("settings.groupStorage")}</span>
    </div>
    <div class="rows">
      <SettingRow
        label={t("settings.musicFolder")}
        hint={settings.outputDir || t("settings.musicFolderHint")}
      >
        {#snippet control()}
          <Button size="sm" onclick={() => void pickMusicFolder()}>
            {t("settings.changeFolder")}
          </Button>
        {/snippet}
      </SettingRow>
      <SettingRow label={t("settings.downloadedSongs")} hint={downloadsHint}>
        {#snippet control()}
          <Button
            size="sm"
            disabled={!canRemoveDownloads}
            onclick={() => (_confirmingRemove = true)}
          >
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
  .panel {
    display: flex;
    flex-direction: column;
    margin-bottom: 18px;
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
    background: var(--surface);
    overflow: hidden;
  }

  .section {
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .section.flush {
    padding-top: 10px;
  }

  .group {
    border-top: 1px solid var(--line);
  }

  .group-head.first {
    padding-top: 16px;
  }

  .group-head {
    padding: 14px 16px 0;
    display: flex;
    align-items: center;
  }

  .divider {
    border-top: 1px solid var(--line);
  }

  .rows > :global(.row + .row) {
    border-top: 1px solid var(--line);
  }

  .label {
    font-size: 11px;
    color: var(--dim);
    letter-spacing: 0.1em;
  }

  .accent-section {
    position: relative;
  }

  .label-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding-right: 96px;
  }

  .label-toggle {
    position: absolute;
    top: 10px;
    right: 16px;
    z-index: 1;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 15px;
  }

  .hint {
    font-size: 11px;
    color: var(--faint);
    line-height: 1.5;
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
</style>
