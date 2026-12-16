<script lang="ts">
  import { onMount } from "svelte";
  import { Image, ImageOff } from "lucide-svelte";
  import { LOCALES, getLocale, setLocale, t, tp } from "@lib/i18n";
  import { isCataloguePath } from "@lib/api/catalogue";
  import ColorPicker from "@components/ColorPicker.svelte";
  import ThemePicker from "@components/ThemePicker.svelte";
  import {
    getThemeBgImage,
    setThemeBgImage,
    getThemeBgBlur,
    setThemeBgBlur,
    getThemeBgDim,
    setThemeBgDim,
    getThemeBgDynamic,
    setThemeBgDynamic,
    refreshThemeBgImage,
    applyBgImage,
  } from "@lib/app/theme";
  import { pointerRatio } from "@lib/ui/pointer";
  import { convertFileSrc } from "@tauri-apps/api/core";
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
  let _bgImage = $state(getThemeBgImage());
  let _bgBlur = $state(getThemeBgBlur());
  let _bgDim = $state(getThemeBgDim());
  let _bgUrl = $state("");
  let _bgDynamic = $state(getThemeBgDynamic());
  let _blurEl = $state<HTMLDivElement | undefined>();
  let _blurDragging = $state(false);

  function setBgBlur(v: number): void {
    const next = Math.round(Math.min(40, Math.max(0, v)));
    _bgBlur = next;
    setThemeBgBlur(next);
    refreshThemeBgImage();
  }

  function onBlurPointer(e: PointerEvent): void {
    if (!_blurEl) return;
    setBgBlur(pointerRatio(_blurEl, e.clientX) * 40);
  }

  function endBlurDrag(e?: PointerEvent): void {
    _blurDragging = false;
    if (e && _blurEl?.hasPointerCapture(e.pointerId)) _blurEl.releasePointerCapture(e.pointerId);
  }

  let _dimEl = $state<HTMLDivElement | undefined>();
  let _dimDragging = $state(false);

  function setBgDim(v: number): void {
    const next = Math.round(Math.min(85, Math.max(0, v)));
    _bgDim = next;
    setThemeBgDim(next);
    refreshThemeBgImage();
  }

  function onDimPointer(e: PointerEvent): void {
    if (!_dimEl) return;
    setBgDim(pointerRatio(_dimEl, e.clientX) * 85);
  }

  function endDimDrag(e?: PointerEvent): void {
    _dimDragging = false;
    if (e && _dimEl?.hasPointerCapture(e.pointerId)) _dimEl.releasePointerCapture(e.pointerId);
  }

  function pickBgImage(): void {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = "image/*";
    input.onchange = () => {
      const file = input.files?.[0];
      if (!file) return;
      const reader = new FileReader();
      reader.onload = () => {
        const src = typeof reader.result === "string" ? reader.result : "";
        if (!src) return;
        if (file.type === "image/gif") {
          if (!setThemeBgImage(src)) toasts.error(t("settings.imageTooLarge"));
          _bgImage = src;
          applyBgImage("custom", src);
          return;
        }
        const imgEl = new window.Image();
        imgEl.onload = () => {
          const max = 1920;
          const scale = Math.min(1, max / Math.max(imgEl.width, imgEl.height));
          const canvas = document.createElement("canvas");
          canvas.width = Math.round(imgEl.width * scale);
          canvas.height = Math.round(imgEl.height * scale);
          const ctx = canvas.getContext("2d");
          if (!ctx) return;
          ctx.drawImage(imgEl, 0, 0, canvas.width, canvas.height);
          const value = canvas.toDataURL("image/jpeg", 0.85);
          if (!setThemeBgImage(value)) toasts.error(t("settings.imageTooLarge"));
          _bgImage = value;
          applyBgImage("custom", value);
        };
        imgEl.src = src;
      };
      reader.readAsDataURL(file);
    };
    input.click();
  }

  function clearBgImage(): void {
    setThemeBgImage("");
    _bgImage = "";
    refreshThemeBgImage();
  }

  function applyBgUrl(): void {
    let value = _bgUrl.trim();
    if (!value) return;
    if (/^[a-zA-Z]:[\\/]/.test(value) || value.startsWith("\\\\")) {
      value = convertFileSrc(value);
    }
    if (!setThemeBgImage(value)) toasts.error(t("settings.imageTooLarge"));
    _bgImage = value;
    applyBgImage("custom", value);
  }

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

  let _pickingFolder = $state(false);

  async function pickMusicFolder(): Promise<void> {
    if (_pickingFolder) return;
    _pickingFolder = true;
    try {
      const picked = await vynl.pickOutputFolder();
      if (picked) await patchSettings({ outputDir: picked });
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
      {#if settings.theme === "custom"}
        <div class="bg-image-row accent-section">
          <div class="label-row">
            <div class="label mono">{t("settings.customBg")}</div>
          </div>
          <div class="label-toggle">
            <span class="label mono">{t("settings.dynamicBg")}</span>
            <Switch
              on={_bgDynamic}
              label={t("settings.dynamicBg")}
              onclick={() => {
                _bgDynamic = !_bgDynamic;
                setThemeBgDynamic(_bgDynamic);
                refreshThemeBgImage();
              }}
            />
          </div>
          <div class="bg-controls">
            <input
              class="bg-url-input mono"
              type="text"
              placeholder={t("settings.imageUrl")}
              bind:value={_bgUrl}
              onkeydown={(e) => {
                if (e.key === "Enter") applyBgUrl();
              }}
            />
            <button
              class="cover-action"
              onclick={pickBgImage}
              aria-label={t("settings.chooseImage")}
              title={t("settings.chooseImage")}
            >
              <Image size={14} stroke-width={1.5} />
            </button>
            {#if _bgImage}
              <button
                class="cover-action"
                onclick={clearBgImage}
                aria-label={t("settings.removeImage")}
                title={t("settings.removeImage")}
              >
                <ImageOff size={14} stroke-width={1.5} />
              </button>
            {/if}
          </div>
          <div class="blur-pair">
            <div class="blur-row">
              <span class="mono blur-label">{t("settings.bgBlur")}</span>
              <div
                class="blur-track"
                class:active={_blurDragging}
                bind:this={_blurEl}
                role="slider"
                aria-label={t("settings.bgBlur")}
                aria-valuemin="0"
                aria-valuemax="40"
                aria-valuenow={_bgBlur}
                tabindex="0"
                onpointerdown={(e) => {
                  if (!_blurEl) return;
                  _blurDragging = true;
                  _blurEl.setPointerCapture(e.pointerId);
                  onBlurPointer(e);
                }}
                onpointermove={(e) => {
                  if (_blurDragging) onBlurPointer(e);
                }}
                onpointerup={endBlurDrag}
                onpointercancel={endBlurDrag}
                onlostpointercapture={() => endBlurDrag()}
                onkeydown={(e) => {
                  if (e.key === "ArrowRight" || e.key === "ArrowUp") {
                    e.preventDefault();
                    setBgBlur(_bgBlur + 1);
                  }
                  if (e.key === "ArrowLeft" || e.key === "ArrowDown") {
                    e.preventDefault();
                    setBgBlur(_bgBlur - 1);
                  }
                }}
              >
                <div class="blur-fill" style:width={`${(_bgBlur / 40) * 100}%`}></div>
                <div class="blur-thumb" style:left={`calc((100% - 10px) * ${_bgBlur / 40})`}></div>
              </div>
            </div>
            <div class="blur-row">
              <span class="mono blur-label">{t("settings.bgDim")}</span>
              <div
                class="blur-track"
                class:active={_dimDragging}
                bind:this={_dimEl}
                role="slider"
                aria-label={t("settings.bgDim")}
                aria-valuemin="0"
                aria-valuemax="85"
                aria-valuenow={_bgDim}
                tabindex="0"
                onpointerdown={(e) => {
                  if (!_dimEl) return;
                  _dimDragging = true;
                  _dimEl.setPointerCapture(e.pointerId);
                  onDimPointer(e);
                }}
                onpointermove={(e) => {
                  if (_dimDragging) onDimPointer(e);
                }}
                onpointerup={endDimDrag}
                onpointercancel={endDimDrag}
                onlostpointercapture={() => endDimDrag()}
                onkeydown={(e) => {
                  if (e.key === "ArrowRight" || e.key === "ArrowUp") {
                    e.preventDefault();
                    setBgDim(_bgDim + 1);
                  }
                  if (e.key === "ArrowLeft" || e.key === "ArrowDown") {
                    e.preventDefault();
                    setBgDim(_bgDim - 1);
                  }
                }}
              >
                <div class="blur-fill" style:width={`${(_bgDim / 85) * 100}%`}></div>
                <div class="blur-thumb" style:left={`calc((100% - 10px) * ${_bgDim / 85})`}></div>
              </div>
            </div>
          </div>
        </div>
      {/if}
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
          <Button size="sm" disabled={_pickingFolder} onclick={() => void pickMusicFolder()}>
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

  .group + .group {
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

  .bg-image-row {
    display: flex;
    flex-direction: column;
    gap: 10px;
    margin-top: 4px;
  }

  .bg-controls {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .bg-url-input {
    width: 220px;
    max-width: 100%;
    height: 30px;
    padding: 0 10px;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
    background: var(--bg);
    color: var(--text);
    font-size: 11px;
  }

  .cover-action {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 30px;
    height: 30px;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
    background: var(--bg-raise);
    color: var(--dim);
    cursor: pointer;
    flex-shrink: 0;
  }

  .cover-action:hover {
    color: var(--text);
    background: var(--surface);
  }

  .blur-pair {
    display: flex;
    gap: 16px;
    flex-wrap: wrap;
  }

  .blur-row {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
  }

  .blur-label {
    font-size: 10px;
    color: var(--dim);
    letter-spacing: 0.08em;
  }

  .blur-track {
    position: relative;
    width: 220px;
    max-width: 100%;
    height: 28px;
    border-radius: var(--radius-sm);
    background: color-mix(in srgb, var(--bg-raise) 80%, transparent);
    border: 1px solid var(--line);
    cursor: pointer;
    touch-action: none;
    user-select: none;
    outline: none;
    overflow: hidden;
  }

  .blur-fill {
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
    background: color-mix(in srgb, var(--accent) 18%, transparent);
    pointer-events: none;
  }

  .blur-thumb {
    position: absolute;
    top: 0;
    width: 10px;
    height: 100%;
    border-radius: 2px;
    background: color-mix(in srgb, var(--accent) 88%, white);
    pointer-events: none;
  }

  .blur-track:focus-visible {
    box-shadow:
      0 0 0 2px var(--accent-soft),
      0 0 0 1px var(--accent);
  }
</style>
