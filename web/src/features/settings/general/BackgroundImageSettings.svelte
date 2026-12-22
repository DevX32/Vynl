<script lang="ts">
  import { Image, ImageOff } from "lucide-svelte";
  import { t } from "@lib/i18n";
  import Switch from "@components/Switch.svelte";
  import { toasts } from "@lib/ui/notch";
  import { pointerRatio } from "@lib/ui/pointer";
  import { convertFileSrc } from "@tauri-apps/api/core";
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

  let _bgImage = $state(getThemeBgImage());
  let _bgBlur = $state(getThemeBgBlur());
  let _bgDim = $state(getThemeBgDim());
  let _bgUrl = $state("");
  let _bgDynamic = $state(getThemeBgDynamic());
  let _blurEl = $state<HTMLDivElement | undefined>();
  let _blurDragging = $state(false);
  let _dimEl = $state<HTMLDivElement | undefined>();
  let _dimDragging = $state(false);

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
    if (/^[a-zA-Z]:[\\/]/.test(value) || value.startsWith("\\\\")) value = convertFileSrc(value);
    if (!setThemeBgImage(value)) toasts.error(t("settings.imageTooLarge"));
    _bgImage = value;
    applyBgImage("custom", value);
  }
</script>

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

<style>
  .bg-image-row {
    display: flex;
    flex-direction: column;
    gap: 10px;
    margin-top: 4px;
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
  .label {
    font-size: 11px;
    color: var(--dim);
    letter-spacing: 0.1em;
  }
  .label-toggle {
    position: absolute;
    top: 0;
    right: 0;
    z-index: 1;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 15px;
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
    top: 0;
    left: 0;
    bottom: 0;
    background: var(--muted);
    transition: width 60ms linear;
  }
  .blur-track.active .blur-fill {
    transition: none;
  }
  .blur-thumb {
    position: absolute;
    top: 50%;
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--dim);
    transform: translateY(-50%);
    transition: left 60ms linear;
  }
  .blur-track.active .blur-thumb {
    transition: none;
  }
  .blur-track.active .blur-thumb,
  .blur-track:hover .blur-thumb {
    background: var(--accent);
  }
</style>
