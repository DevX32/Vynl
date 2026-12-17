<script lang="ts">
  import { RefreshCw, ShieldAlert, WifiOff } from "lucide-svelte";
  import { t } from "@lib/i18n";
  import ModalShell from "@components/ModalShell.svelte";
  import Button from "@components/Button.svelte";
  import Switch from "@components/Switch.svelte";
  import {
    closeMobileSyncUi,
    getMobileSyncBusy,
    getMobileSyncLoading,
    getMobileSyncRotating,
    getMobileSyncStatus,
    rotateMobileSyncPin,
    setMobileSyncEnabled,
  } from "@state/mobile-sync.svelte";

  const status = $derived(getMobileSyncStatus());
  const busy = $derived(getMobileSyncBusy());
  const rotating = $derived(getMobileSyncRotating());
  const loading = $derived(getMobileSyncLoading());
</script>

<ModalShell
  title={t("settings.mobileSync")}
  ariaLabel={t("settings.mobileSync")}
  onClose={closeMobileSyncUi}
  panelClass="mobile-sync-panel"
>
  <div class="body">
    {#if loading && !status}
      <div class="empty mono">{t("settings.mobileSyncLoading")}</div>
    {:else if !status}
      <div class="empty mono">{t("settings.mobileSyncUnavailable")}</div>
    {:else}
      <div class="row-toggle">
        <div class="text">
          <div class="hint mono">{t("settings.mobileSyncHint")}</div>
        </div>
        <Switch
          on={status.enabled}
          disabled={busy}
          label={t("settings.mobileSyncToggle")}
          onclick={() => void setMobileSyncEnabled(!status!.enabled)}
        />
      </div>

      {#if status.enabled}
        {#if !status.running}
          <div class="notice warn">
            <WifiOff size={14} stroke-width={1.5} />
            <span class="mono">{t("settings.mobileSyncNotRunning")}</span>
          </div>
        {/if}

        <div class="qr-wrap">
          {#if status.qrSvg}
            <img
              class="qr"
              alt={t("settings.mobileSyncQr")}
              draggable="false"
              src={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(status.qrSvg)}`}
            />
            <div class="qr-cap mono">{t("settings.mobileSyncQr")}</div>
          {:else}
            <div class="qr qr-empty mono">
              {t("settings.mobileSyncNoNetwork")}
            </div>
          {/if}

          <div class="qr-actions">
            <Button size="sm" onclick={() => void rotateMobileSyncPin()} disabled={busy}>
              <span class="qr-icon">
                <RefreshCw size={13} stroke-width={1.5} class={rotating ? "spin" : ""} />
              </span>
              {t("settings.mobileSyncNewQr")}
            </Button>
          </div>
        </div>

        <div class="notice insecure">
          <ShieldAlert size={14} stroke-width={1.5} />
          <span class="mono">{t("settings.mobileSyncInsecureNotice")}</span>
        </div>

        <div class="foot mono">{t("settings.mobileSyncFoot")}</div>
      {/if}
    {/if}
  </div>
</ModalShell>

<style>
  :global(.mobile-sync-panel) {
    width: min(560px, calc(100vw - 40px));
    max-height: 85vh;
  }

  .qr-icon {
    display: inline-flex;
    align-items: center;
  }

  .qr-actions :global(button:disabled) {
    opacity: 0.75;
  }

  .qr-icon :global(.spin) {
    animation: msync-spin 0.7s linear infinite;
  }

  @keyframes msync-spin {
    to {
      transform: rotate(360deg);
    }
  }

  .body {
    padding: 18px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .empty {
    font-size: 12px;
    color: var(--dim);
    padding: 12px 0;
  }

  .row-toggle {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 16px;
  }

  .hint {
    font-size: 11px;
    color: var(--dim);
    line-height: 1.6;
    max-width: 340px;
  }

  .notice {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--line);
    background: var(--surface);
    font-size: 10.5px;
    line-height: 1.6;
  }

  .notice :global(svg) {
    flex-shrink: 0;
    margin-top: 1px;
  }

  .notice.warn {
    color: var(--amber);
  }

  .notice.insecure {
    color: var(--dim);
  }

  .qr-wrap {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    padding: 16px;
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
    background: var(--surface);
  }

  .qr {
    width: 220px;
    height: 220px;
    display: block;
    border-radius: var(--radius-sm);
    background: #fff;
    padding: 10px;
  }

  .qr-empty {
    display: flex;
    align-items: center;
    justify-content: center;
    text-align: center;
    color: var(--faint);
    font-size: 11px;
    line-height: 1.6;
    padding: 18px;
  }

  .qr-cap {
    font-size: 10px;
    letter-spacing: 0.1em;
    text-transform: uppercase;
    color: var(--faint);
  }

  .qr-actions {
    margin-top: 2px;
  }

  .foot {
    font-size: 10px;
    color: var(--faint);
    line-height: 1.6;
  }

  @media (prefers-reduced-motion: reduce) {
    .qr-icon :global(.spin) {
      animation-duration: 2.4s;
    }
  }
</style>
