<script lang="ts">
  import {
    createJam,
    joinJam,
    leaveJam,
    endJam,
    sendJamControl,
    getJamCode,
    getJamMembers,
    getJamHost,
    getJamYou,
    getJamControl,
    isJamConnected,
    isJamConnecting,
    isJamHost,
    getJamError,
    normalizeJamCode,
  } from "@state/listen-together.svelte";
  import { resolveDisplayName } from "@lib/app/nickname.svelte";
  import { getCurrentSettings } from "@state/settings.svelte";
  import { t } from "@lib/i18n";
  import { toasts } from "@lib/ui/notch";
  import { vynl } from "@lib/api/vynl";
  import { Copy, LoaderCircle, LogOut, Power } from "lucide-svelte";
  import Switch from "@components/Switch.svelte";
  import Button from "@components/Button.svelte";

  let codeInput = $state("");
  const code = $derived(getJamCode());
  const members = $derived(getJamMembers());
  const connected = $derived(isJamConnected());
  const connecting = $derived(isJamConnecting());
  const host = $derived(isJamHost());
  const hostId = $derived(getJamHost());
  const you = $derived(getJamYou());
  const err = $derived(getJamError());
  const control = $derived(getJamControl());

  function name(): string {
    return resolveDisplayName(getCurrentSettings().displayName);
  }
  async function copyCode(): Promise<void> {
    if (!code) return;
    try {
      await vynl.copyText(code);
      toasts.success(t("lyrics.copied"));
    } catch {
      toasts.error(t("lyrics.copyFailed"));
    }
  }
</script>

<div class="listen">
  {#if connected}
    {#if connecting}
      <p class="hint connecting">
        <LoaderCircle size={13} stroke-width={2} class="spin" />
        <span>{t("listenAlong.reconnecting")}</span>
      </p>
    {/if}

    <div class="block">
      <div class="label">{t("listenAlong.roomCode")}</div>
      <div class="code-row">
        <span class="code">{code}</span>
        <button class="icon-btn" onclick={copyCode} aria-label={t("listenAlong.copyCode")}>
          <Copy size={14} stroke-width={1.5} />
        </button>
      </div>
      {#if !host}
        <p class="hint following">
          {t("listenAlong.followingHost")}{#if control}
            · {t("listenAlong.guestControlHint")}{/if}
        </p>
      {/if}
    </div>

    <div class="block">
      <div class="label-row">
        <div class="label">{t("listenAlong.inRoom")}</div>
        <span class="count mono">{members.length}</span>
      </div>
      <div class="members">
        {#each members as m (m.id)}
          <div class="member">
            <span class="dot"></span>
            <span class="member-name">{m.name}</span>
            {#if m.id === hostId}
              <span class="tag">{t("listenAlong.host")}</span>
            {/if}
            {#if m.id === you}
              <span class="tag">{t("listenAlong.you")}</span>
            {/if}
          </div>
        {/each}
      </div>
    </div>

    {#if host}
      <div class="control-row">
        <span class="control-label">{t("listenAlong.allowGuestControl")}</span>
        <Switch
          on={control}
          label={t("listenAlong.allowGuestControl")}
          onclick={() => sendJamControl(!control)}
        />
      </div>
    {/if}

    <div class="actions">
      <Button variant="ghost" onclick={leaveJam}>
        <LogOut size={13} stroke-width={1.5} /><span>{t("listenAlong.leave")}</span>
      </Button>
      {#if host}
        <Button variant="danger" onclick={endJam}>
          <Power size={13} stroke-width={1.5} /><span>{t("listenAlong.endRoom")}</span>
        </Button>
      {/if}
    </div>
  {:else if connecting}
    <div class="block">
      <p class="hint connecting">
        <LoaderCircle size={13} stroke-width={2} class="spin" />
        <span>
          {code ? t("listenAlong.connectingTo", { code }) : t("listenAlong.title")}
        </span>
      </p>
      <Button variant="ghost" onclick={leaveJam}>{t("common.cancel")}</Button>
    </div>
  {:else}
    <div class="block">
      <p class="hint">{t("listenAlong.createOrJoinHint")}</p>
      <Button variant="primary" onclick={() => createJam(name())}>
        {t("listenAlong.createRoom")}
      </Button>
    </div>

    <div class="block join">
      <label class="label" for="jam-code">{t("listenAlong.joinRoom")}</label>
      <div class="join-row">
        <input
          id="jam-code"
          class="input join-input"
          placeholder="ABC234"
          bind:value={codeInput}
          maxlength="8"
          autocomplete="off"
          autocorrect="off"
          autocapitalize="off"
          spellcheck="false"
          aria-autocomplete="none"
          onkeydown={(e) =>
            e.key === "Enter" && normalizeJamCode(codeInput) && joinJam(codeInput, name())}
        />
        <Button
          variant="ghost"
          onclick={() => joinJam(codeInput, name())}
          disabled={!normalizeJamCode(codeInput)}
        >
          {t("listenAlong.join")}
        </Button>
      </div>
    </div>
  {/if}

  {#if err}
    <p class="error">{err}</p>
  {/if}
</div>

<style>
  .listen {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .block {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .hint {
    margin: 0;
    font-size: 12px;
    color: var(--dim);
    line-height: 1.4;
  }

  .label {
    font-size: 10px;
    color: var(--faint);
    letter-spacing: 0.12em;
    text-transform: uppercase;
  }

  .label-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .count {
    position: relative;
    z-index: 0;
    width: 22px;
    height: 22px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 9.5px;
    color: var(--dim);
    font-variant-numeric: tabular-nums;
    flex-shrink: 0;
    margin: 3px;
  }
  .count::before {
    content: "";
    position: absolute;
    inset: 0;
    z-index: -1;
    transform: rotate(45deg);
    background: var(--bg-raise);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
  }

  .join-row,
  .code-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .actions {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin-top: 4px;
    padding-top: 12px;
    border-top: 1px solid var(--line);
  }

  .input {
    flex: 1;
    min-width: 0;
    padding: 9px 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--line);
    background: var(--bg);
    color: var(--text);
    font-size: 12px;
    outline: none;
    transition: border-color 0.15s;
  }

  .input:focus {
    border-color: color-mix(in srgb, var(--accent) 45%, transparent);
  }

  .join-input {
    font-family: var(--font-mono);
    text-transform: uppercase;
  }

  .control-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    width: 100%;
    padding: 9px 12px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--line);
    background: var(--bg-raise);
  }

  .control-label {
    font-size: 12px;
    letter-spacing: 0.04em;
    color: var(--text);
  }

  .icon-btn:focus-visible {
    outline: 2px solid color-mix(in srgb, var(--accent) 65%, transparent);
    outline-offset: 2px;
  }

  .hint.connecting {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .following {
    color: var(--accent);
  }

  .code {
    font-family: var(--font-mono);
    font-size: 22px;
    font-weight: 600;
    letter-spacing: 0.14em;
    color: var(--text);
  }

  .icon-btn {
    width: 32px;
    height: 32px;
    cursor: pointer;
  }

  .members {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .member {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    color: var(--text);
  }

  .dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent);
    flex-shrink: 0;
  }

  .member-name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .tag {
    margin-left: auto;
    font-size: 10px;
    color: var(--faint);
  }

  .error {
    margin: 0;
    font-size: 11px;
    color: var(--red);
    line-height: 1.4;
  }
</style>
