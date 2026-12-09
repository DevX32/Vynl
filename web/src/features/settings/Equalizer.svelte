<script lang="ts">
  import { RotateCcw } from "lucide-svelte";
  import { t } from "@lib/i18n";
  import { getCurrentSettings, patchSettings } from "@state/settings.svelte";
  import { clamp01 } from "@lib/ui/pointer";
  import { EQ_PRESETS, type EqPreset } from "@lib/app/constants";
  import {
    eqBands,
    eqFlat,
    eqMaxDb,
    eqMinDb,
    eqResidualBoostDb,
  } from "@lib/playback/eq-engine.svelte";
  import EqCurve from "./EqCurve.svelte";
  import Button from "@components/Button.svelte";
  import Switch from "@components/Switch.svelte";

  const settings = $derived(getCurrentSettings());

  const THUMB = 10;
  const RANGE = (): number => eqMaxDb() - eqMinDb();

  let bands = $state<number[]>(eqFlat());
  let touched = $state(false);

  $effect(() => {
    if (touched) return;
    const stored = settings.eqBands ?? [];
    const next = eqBands().map((_, i) => (Number.isFinite(stored[i]) ? stored[i] : 0));
    if (next.some((v, i) => v !== bands[i])) bands = next;
  });

  let patchTimer: ReturnType<typeof setTimeout> | null = null;
  function scheduleBands(): void {
    if (patchTimer) clearTimeout(patchTimer);
    patchTimer = setTimeout(() => {
      patchTimer = null;
      void patchSettings({ eqBands: [...bands] });
    }, 160);
  }

  function setEnabled(on: boolean): void {
    void patchSettings({ eqEnabled: on });
  }

  function applyPreset(preset: EqPreset): void {
    touched = true;
    const count = eqBands().length;
    const gains = preset.gains.slice(0, count);
    while (gains.length < count) gains.push(0);
    bands = gains;
    scheduleBands();
  }

  function resetAll(): void {
    touched = true;
    bands = eqFlat();
    scheduleBands();
  }

  const activePreset = $derived(
    EQ_PRESETS.find(
      (p) => p.gains.length === bands.length && p.gains.every((g, i) => g === bands[i]),
    )?.id ?? null,
  );

  const designReady = $derived(eqBands().length > 0);
  const isModified = $derived(bands.some((g) => g !== 0));
  const clipRisk = $derived(eqResidualBoostDb(bands) > 6);

  function ratio(i: number): number {
    return (bands[i] - eqMinDb()) / RANGE();
  }

  function freqLabel(freq: number): string {
    return freq >= 1000 ? `${freq / 1000}k` : String(freq);
  }

  function dbLabel(db: number): string {
    return db > 0 ? `+${db} dB` : `${db} dB`;
  }

  function setBand(i: number, db: number): void {
    db = Math.max(eqMinDb(), Math.min(eqMaxDb(), Math.round(db)));
    if (db === bands[i]) return;
    touched = true;
    bands[i] = db;
    scheduleBands();
  }

  function bandFromPointer(e: PointerEvent, i: number): void {
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const r = clamp01((e.clientX - rect.left) / rect.width);
    setBand(i, eqMinDb() + r * RANGE());
  }

  function bandDown(e: PointerEvent, i: number): void {
    if (!settings.eqEnabled) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    bandFromPointer(e, i);
  }

  function bandMove(e: PointerEvent, i: number): void {
    if (e.buttons !== 1) return;
    bandFromPointer(e, i);
  }

  function bandKey(e: KeyboardEvent, i: number): void {
    if (!settings.eqEnabled) return;
    let db = bands[i];
    switch (e.key) {
      case "ArrowUp":
      case "ArrowRight":
        db += 1;
        break;
      case "ArrowDown":
      case "ArrowLeft":
        db -= 1;
        break;
      case "PageUp":
        db += 3;
        break;
      case "PageDown":
        db -= 3;
        break;
      case "Home":
      case "Delete":
      case "Backspace":
        db = 0;
        break;
      default:
        return;
    }
    e.preventDefault();
    setBand(i, db);
  }
</script>

<div class="section">
  <div class="head">
    <div class="head-text">
      <div class="hint mono">
        {settings.eqEnabled ? t("settings.equalizerHint") : t("settings.equalizerHintOff")}
      </div>
    </div>
    <div class="head-actions">
      <button
        class="reset"
        class:ready={isModified}
        onclick={resetAll}
        disabled={!settings.eqEnabled || !isModified}
        aria-label={t("common.reset")}
      >
        <RotateCcw size={13} stroke-width={1.6} />
      </button>
      <Switch
        on={settings.eqEnabled}
        label={t("settings.equalizerToggle")}
        onclick={() => setEnabled(!settings.eqEnabled)}
      />
    </div>
  </div>

  {#if !designReady}
    <div class="unavailable mono">{t("eq.unavailable")}</div>
  {:else}
    <div class="eq" class:off={!settings.eqEnabled}>
      <div class="layout">
        <div class="curve-panel">
          <div class="panel-top">
            <span class="panel-label mono">{t("settings.eqResponseCurve")}</span>
            {#if clipRisk}
              <span class="warn mono">{t("eq.clipRisk")}</span>
            {/if}
          </div>
          <EqCurve {bands} disabled={!settings.eqEnabled} />
        </div>

        <div class="preset-panel">
          <div class="panel-label mono">{t("eq.presetsHeading")}</div>
          <div class="chips">
            {#each EQ_PRESETS as preset (preset.id)}
              <Button
                size="sm"
                selected={activePreset === preset.id}
                disabled={!settings.eqEnabled}
                onclick={() => applyPreset(preset)}
              >
                {t(preset.labelKey)}
              </Button>
            {/each}
          </div>
        </div>
      </div>

      <div class="bands">
        {#each eqBands() as freq, i (freq)}
          <div class="band-row">
            <div class="freq mono">{freqLabel(freq)}</div>
            <div
              class="track"
              style:--fill={`${ratio(i) * 100}%`}
              role="slider"
              tabindex={settings.eqEnabled ? 0 : -1}
              aria-label={`${freqLabel(freq)} ${t("settings.equalizerBand")}`}
              aria-valuemin={eqMinDb()}
              aria-valuemax={eqMaxDb()}
              aria-valuenow={bands[i]}
              aria-valuetext={dbLabel(bands[i])}
              aria-disabled={!settings.eqEnabled}
              onpointerdown={(e) => bandDown(e, i)}
              onpointermove={(e) => bandMove(e, i)}
              ondblclick={() => setBand(i, 0)}
              onkeydown={(e) => bandKey(e, i)}
            >
              <span class="zero"></span>
              <span class="thumb" style:left={`calc((100% - ${THUMB}px) * ${ratio(i)})`}></span>
            </div>
            <div class="db mono" class:boost={bands[i] > 0} class:cut={bands[i] < 0}>
              {dbLabel(bands[i])}
            </div>
          </div>
        {/each}
      </div>
    </div>
  {/if}
</div>

<style>
  .section {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 16px;
  }

  .head-text {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
  }

  .hint {
    font-size: 11px;
    color: var(--faint);
    line-height: 1.5;
  }

  .head-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-shrink: 0;
  }

  .reset {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    border-radius: var(--radius-sm);
    border: 1px solid transparent;
    color: var(--faint);
    opacity: 0;
    transition:
      opacity 0.15s,
      color 0.15s,
      background 0.15s;
  }
  .reset.ready {
    opacity: 1;
  }
  .reset:hover:not(:disabled) {
    color: var(--text);
    background: var(--bg-raise);
  }
  .reset:disabled {
    cursor: default;
  }

  .unavailable {
    font-size: 11px;
    color: var(--faint);
    padding: 24px 0;
    text-align: center;
  }

  .eq {
    display: flex;
    flex-direction: column;
    gap: 16px;
    transition: opacity 0.2s;
  }
  .eq.off {
    opacity: 0.45;
    pointer-events: none;
  }

  .layout {
    display: grid;
    grid-template-columns: minmax(0, 1.4fr) minmax(0, 1fr);
    gap: 12px;
  }

  .curve-panel,
  .preset-panel {
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
    background: var(--bg);
    padding: 12px;
    min-width: 0;
  }

  .curve-panel {
    padding-bottom: 8px;
  }

  .panel-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    margin-bottom: 10px;
  }

  .panel-label {
    font-size: 10px;
    color: var(--faint);
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .warn {
    font-size: 10px;
    color: var(--amber);
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 10px;
  }

  .bands {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .band-row {
    display: grid;
    grid-template-columns: 44px minmax(0, 1fr) 56px;
    align-items: center;
    gap: 12px;
  }

  .freq {
    font-size: 11px;
    color: var(--dim);
  }

  .db {
    font-size: 11px;
    color: var(--faint);
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .db.boost {
    color: var(--accent);
  }
  .db.cut {
    color: var(--dim);
  }

  .track {
    position: relative;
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

  .track::before {
    content: "";
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
    width: var(--fill, 50%);
    background: color-mix(in srgb, var(--accent) 18%, transparent);
  }

  .track:focus-visible {
    box-shadow:
      0 0 0 2px var(--accent-soft),
      0 0 0 1px var(--accent);
  }

  .zero {
    position: absolute;
    left: 50%;
    top: 4px;
    bottom: 4px;
    width: 1px;
    background: var(--line-strong);
    opacity: 0.8;
  }

  .thumb {
    position: absolute;
    top: 0;
    width: 10px;
    height: 100%;
    border-radius: 2px;
    background: color-mix(in srgb, var(--accent) 88%, white);
    box-shadow: none;
    pointer-events: none;
  }

  @media (max-width: 800px) {
    .layout {
      grid-template-columns: 1fr;
    }
  }
</style>
