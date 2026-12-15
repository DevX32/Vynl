<script lang="ts">
  import { ArrowRight } from "lucide-svelte";
  import { getCurrentSettings, patchSettings } from "@state/settings.svelte";
  import { getNickname, rollNickname } from "@lib/app/nickname.svelte";
  import { completeOnboarding } from "@lib/app/onboarding.svelte";
  import { LOCALES, getLocale, setLocale, t } from "@lib/i18n";
  import ThemePicker from "@components/ThemePicker.svelte";
  import ColorPicker from "@components/ColorPicker.svelte";
  import Button from "@components/Button.svelte";
  import { ACCENT_PRESETS, applyAccentColor } from "@lib/util/color";
  import { vynl } from "@lib/api/vynl";

  let { onComplete }: { onComplete: () => void } = $props();

  let step = $state<1 | 2 | 3>(1);
  let name = $state(getCurrentSettings().displayName);
  let placeholder = $state(getNickname());
  let saving = $state(false);
  let pickingFolder = $state(false);
  const settings = $derived(getCurrentSettings());

  function nextStep() {
    if (step < 3) step = (step + 1) as 1 | 2 | 3;
  }

  function prevStep() {
    if (step > 1) step = (step - 1) as 1 | 2 | 3;
  }

  async function pickFolder() {
    if (pickingFolder) return;
    pickingFolder = true;
    try {
      const picked = await vynl.pickOutputFolder();
      if (picked) await patchSettings({ outputDir: picked });
    } catch (e) {
      console.warn("pick folder failed:", e);
    } finally {
      pickingFolder = false;
    }
  }

  async function finish() {
    if (saving) return;
    saving = true;
    await completeOnboarding(name);
    onComplete();
  }

  function roll() {
    name = rollNickname();
    placeholder = name;
  }

  function onKeydown(e: KeyboardEvent) {
    if (e.key === "Enter") {
      if (step === 1) nextStep();
      else if (step === 3) void finish();
    }
  }
</script>

<div class="onboarding" role="main" aria-label={t("onboarding.setName")}>
  <div class="card">
    <div class="kicker">{t("onboarding.getStarted")}</div>
    <div class="steps" aria-label={t("onboarding.steps")}>
      <span class="step-dot" class:active={step === 1}></span>
      <span class="step-dot" class:active={step === 2}></span>
      <span class="step-dot" class:active={step === 3}></span>
    </div>

    {#if step === 1}
      <h1>
        {t("onboarding.chooseLanguageLine1")}<br />{t("onboarding.chooseLanguageLine2")}
      </h1>
      <p class="sub">{t("onboarding.changeLater")}</p>

      <label class="field">
        <span class="field-label">{t("settings.language")}</span>
        <div class="lang-options">
          {#each LOCALES as locale (locale.id)}
            <button
              type="button"
              class="lang-opt"
              class:selected={getLocale() === locale.id}
              onclick={() => setLocale(locale.id)}
            >
              {locale.label}
            </button>
          {/each}
        </div>
      </label>

      <button class="btn cta" onclick={nextStep}>
        <span>{t("onboarding.continue")}</span>
        <ArrowRight size={17} stroke-width={2} />
      </button>
    {:else if step === 2}
      <h1>
        {t("onboarding.lookTitleLine1")}<br />{t("onboarding.lookTitleLine2")}
      </h1>
      <p class="sub">{t("onboarding.lookHint")}</p>

      <div class="fields">
        <div class="field">
          <span class="field-label">{t("settings.theme")}</span>
          <ThemePicker
            value={settings.theme}
            accent={settings.accentColor}
            label={t("settings.themePicker")}
            onchange={(id) => void patchSettings({ theme: id })}
          />
        </div>

        <div class="field">
          <span class="field-label">{t("settings.accentColor")}</span>
          <ColorPicker
            value={settings.accentColor}
            presets={ACCENT_PRESETS}
            label={t("settings.accentColorCustom")}
            onpreview={(hex) => applyAccentColor(hex, false, false)}
            onchange={(hex) => void patchSettings({ accentColor: hex })}
          />
        </div>

        <div class="field">
          <span class="field-label">{t("settings.musicFolder")}</span>
          <div class="folder-row">
            <div class="folder-path mono" title={settings.outputDir}>
              {settings.outputDir || t("settings.musicFolderHint")}
            </div>
            <Button size="sm" disabled={pickingFolder} onclick={() => void pickFolder()}>
              {t("settings.changeFolder")}
            </Button>
          </div>
        </div>
      </div>

      <div class="actions">
        <button class="btn secondary" type="button" onclick={prevStep}>
          {t("common.back")}
        </button>
        <button class="btn cta" onclick={nextStep}>
          <span>{t("onboarding.continue")}</span>
          <ArrowRight size={17} stroke-width={2} />
        </button>
      </div>
    {:else}
      <h1>
        {t("onboarding.nameTitleLine1")}<br />{t("onboarding.nameTitleLine2")}
      </h1>
      <p class="sub">{t("onboarding.nameHint")}</p>

      <label class="field">
        <span class="field-label">{t("onboarding.yourName")}</span>
        <!-- svelte-ignore a11y_autofocus -->
        <input
          class="dlg-input name-input"
          bind:value={name}
          {placeholder}
          maxlength={32}
          autocomplete="off"
          autofocus
          onkeydown={onKeydown}
        />
      </label>
      <div class="row">
        <span class="hint">{t("onboarding.blankNickname")}</span>
        <button class="roll" type="button" onclick={roll}>
          {t("common.roll")}
        </button>
      </div>

      <div class="actions">
        <button class="btn secondary" type="button" onclick={prevStep} disabled={saving}>
          {t("common.back")}
        </button>
        <button class="btn cta" disabled={saving} onclick={finish}>
          <span>{saving ? t("onboarding.saving") : t("onboarding.startListening")}</span>
          <ArrowRight size={17} stroke-width={2} />
        </button>
      </div>
    {/if}
  </div>
</div>

<style>
  .onboarding {
    position: fixed;
    inset: 0;
    z-index: 1000;
    background: var(--bg);
    display: grid;
    place-items: center;
    overflow: auto;
  }

  .card {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    width: min(460px, calc(100vw - 48px));
    padding: 24px;
  }

  .kicker {
    font-family: var(--font-mono);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.28em;
    color: var(--faint);
    margin-bottom: 24px;
  }

  h1 {
    font-family: var(--font-display);
    font-size: 44px;
    line-height: 1.04;
    font-weight: 650;
    letter-spacing: -0.035em;
    color: var(--text);
    margin: 0;
  }

  .sub {
    color: var(--dim);
    font-size: 13.5px;
    line-height: 1.55;
    margin: 14px 0 26px;
    max-width: 400px;
  }

  .fields {
    display: flex;
    flex-direction: column;
    gap: 20px;
    width: 100%;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 10px;
    width: 100%;
    text-align: left;
  }

  .field-label {
    font-family: var(--font-mono);
    font-size: 10.5px;
    font-weight: 700;
    letter-spacing: 0.14em;
    color: var(--faint);
  }

  .name-input {
    font-size: 15px;
    padding: 11px 12px;
  }

  .row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    width: 100%;
    margin-top: 8px;
  }

  .hint {
    color: var(--faint);
    font-size: 12px;
  }

  .roll {
    background: none;
    border: 0;
    color: var(--accent);
    font-weight: 650;
    font-size: 13px;
    padding: 6px 8px;
    border-radius: var(--radius-sm);
    cursor: pointer;
  }

  .roll:hover {
    background: var(--accent-soft);
  }

  .cta {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    width: 100%;
    height: 52px;
    margin-top: 22px;
    font-size: 14px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    background: color-mix(in srgb, var(--accent) 20%, transparent);
    color: var(--accent);
    border-color: color-mix(in srgb, var(--accent) 30%, transparent);
    box-shadow: none;
  }

  .cta:hover {
    background: color-mix(in srgb, var(--accent) 28%, transparent);
  }

  .steps {
    display: flex;
    gap: 8px;
    justify-content: center;
    margin: 0 0 20px;
  }

  .step-dot {
    width: 28px;
    height: 3px;
    border-radius: 999px;
    background: var(--line-strong);
    transition:
      background 0.2s ease,
      width 0.2s ease;
  }

  .step-dot.active {
    background: var(--accent);
    width: 40px;
  }

  .actions {
    display: flex;
    gap: 10px;
    width: 100%;
    margin-top: 22px;
  }

  .actions .cta {
    margin-top: 0;
    flex: 1;
  }

  .secondary {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    height: 52px;
    padding: 0 18px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--line-strong);
    background: transparent;
    color: var(--text);
    font: 600 13px inherit;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    cursor: pointer;
  }

  .secondary:hover:not(:disabled) {
    background: var(--bg-raise);
  }

  .secondary:disabled {
    opacity: 0.5;
    cursor: default;
  }

  .lang-options {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }

  .lang-opt {
    flex: 1;
    min-width: 0;
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--line);
    background: var(--bg-raise);
    color: var(--dim);
    font: 500 13px inherit;
    cursor: pointer;
    transition:
      border-color 0.15s,
      color 0.15s,
      background 0.15s;
  }

  .lang-opt:hover {
    color: var(--text);
    border-color: var(--line-strong);
  }

  .lang-opt.selected {
    color: var(--accent);
    border-color: color-mix(in srgb, var(--accent) 40%, transparent);
    background: color-mix(in srgb, var(--accent) 10%, transparent);
  }

  .folder-row {
    display: flex;
    align-items: stretch;
    gap: 10px;
  }

  .folder-row :global(.btn) {
    height: auto;
    padding: 10px 14px;
  }

  .folder-path {
    flex: 1;
    min-width: 0;
    font-size: 11px;
    color: var(--dim);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    padding: 10px 12px;
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
    background: var(--bg-raise);
  }
</style>
