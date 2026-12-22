<script lang="ts">
  import { onDestroy } from "svelte";
  import { Dices, X } from "lucide-svelte";
  import { Blobatar } from "@blobatar/svelte";
  import {
    avatarProps,
    getAvatarCustom,
    saveAvatarCustom,
    randomAvatarSeed,
    avatarRevision,
  } from "@lib/media/blobatar.svelte";
  import { t } from "@lib/i18n";
  import { getCurrentSettings, patchSettings } from "@state/settings.svelte";
  import { getNickname, rollNickname, resolveDisplayName } from "@lib/app/nickname.svelte";
  import ModalShell from "@components/ModalShell.svelte";
  import Button from "@components/Button.svelte";

  let { onclose }: { onclose: () => void } = $props();

  let custom = $state(getAvatarCustom());
  let displayNameInput = $state<HTMLInputElement>();
  let rolling = $state(false);
  let displayNameTimer: ReturnType<typeof setTimeout> | null = null;
  let rollTimer: ReturnType<typeof setTimeout> | null = null;

  const settings = $derived(getCurrentSettings());
  const displayName = $derived(resolveDisplayName(settings.displayName));
  const customSeed = $derived(custom.seed.trim());
  const avatar = $derived.by(() => {
    void avatarRevision();
    return avatarProps(customSeed || displayName, 96);
  });

  function rerollAvatar(): void {
    custom = { ...custom, seed: randomAvatarSeed() };
    saveAvatarCustom(custom);
  }

  function debouncedDisplayNamePatch(value: string): void {
    if (displayNameTimer) clearTimeout(displayNameTimer);
    displayNameTimer = setTimeout(() => {
      void patchSettings({ displayName: value });
      displayNameTimer = null;
    }, 300);
  }

  function rollDisplayName(): void {
    if (rolling) return;
    if (displayNameTimer) {
      clearTimeout(displayNameTimer);
      displayNameTimer = null;
    }
    const next = rollNickname();
    if (displayNameInput) displayNameInput.value = next;
    void patchSettings({ displayName: next });
    rolling = true;
    rollTimer = setTimeout(() => {
      rolling = false;
      rollTimer = null;
    }, 450);
  }

  function flushDisplayName(): void {
    if (!displayNameTimer) return;
    clearTimeout(displayNameTimer);
    displayNameTimer = null;
    const value = displayNameInput?.value;
    if (value !== undefined && value !== getCurrentSettings().displayName) {
      void patchSettings({ displayName: value });
    }
  }

  onDestroy(() => {
    flushDisplayName();
    if (rollTimer) clearTimeout(rollTimer);
  });
</script>

<ModalShell ariaLabel={t("settings.groupProfile")} onClose={onclose} panelClass="profile-panel">
  {#snippet header()}
    <div class="head">
      <span class="brand mono">VYNL</span>
      <button class="icon-btn close-btn" onclick={onclose} aria-label={t("common.close")}>
        <X size={12} stroke-width={1.6} />
      </button>
    </div>
  {/snippet}

  <div class="body">
    <div class="banner">
      <Blobatar {...avatar} class="avatar" />
      <div class="banner-copy">
        <span class="banner-title">{displayName}</span>
        <span class="banner-hint">{t("settings.profileHint")}</span>
      </div>
      <button
        type="button"
        class="reroll-btn"
        onclick={rerollAvatar}
        aria-label={t("settings.avatarReroll")}
      >
        <Dices size={15} stroke-width={1.6} />
      </button>
    </div>

    <div class="row-group">
      <div class="name-block">
        <label class="field-label mono" for="profile-nickname">{t("settings.nickname")}</label>
        <input
          id="profile-nickname"
          class="dlg-input input-control"
          bind:this={displayNameInput}
          value={settings.displayName}
          oninput={(e) => debouncedDisplayNamePatch(e.currentTarget.value)}
          spellcheck={false}
          placeholder={getNickname()}
        />
        <div class="hint-row">
          <div class="name-hint mono">{t("settings.nicknameHint")}</div>
          <Button size="sm" onclick={rollDisplayName} disabled={rolling}>
            {t("common.roll")}
          </Button>
        </div>
      </div>
    </div>
  </div>
</ModalShell>

<style>
  :global(.profile-panel) {
    width: min(500px, calc(100vw - 48px));
    max-height: 85vh;
  }

  .head {
    display: flex;
    flex-shrink: 0;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 13px 16px;
    border-bottom: 1px solid var(--line);
  }

  .brand {
    color: var(--faint);
    font-size: 10px;
    letter-spacing: 0.2em;
    line-height: 1;
  }

  .body {
    display: flex;
    flex-direction: column;
    overflow-y: auto;
  }

  .banner {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 14px 16px;
    border-bottom: 1px solid var(--line);
    background: var(--bg);
  }

  :global(.avatar) {
    width: 52px;
    height: 52px;
    flex-shrink: 0;
    border-radius: 50%;
    transform: scale(1.16);
  }

  .reroll-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    flex-shrink: 0;
    align-self: center;
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--faint);
    transform: rotate(45deg);
    cursor: pointer;
    transition:
      color 0.15s,
      background 0.15s;
  }

  .reroll-btn :global(svg) {
    transform: rotate(-45deg);
  }

  .reroll-btn:hover {
    color: var(--text);
    background: var(--bg-raise);
  }

  .banner-copy {
    display: flex;
    min-width: 0;
    flex-direction: column;
    gap: 3px;
  }

  .banner-title {
    color: var(--text);
    font-size: 14px;
    font-weight: 600;
    overflow-wrap: anywhere;
    line-height: 1.25;
  }

  .banner-hint {
    color: var(--faint);
    font-size: 10px;
    line-height: 1.45;
  }

  .row-group {
    display: flex;
    flex-direction: column;
    border-bottom: 1px solid var(--line);
  }

  .name-block {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 14px 16px;
  }

  .field-label {
    color: var(--faint);
    font-size: 9px;
    letter-spacing: 0.16em;
    text-transform: uppercase;
  }

  .input-control {
    width: 100%;
  }

  .hint-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }

  .name-hint {
    flex: 1;
    min-width: 0;
    color: var(--faint);
    font-size: 10px;
    line-height: 1.45;
  }
</style>
