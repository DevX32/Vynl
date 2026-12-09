<script lang="ts">
  import type { Snippet } from "svelte";
  import ModalShell from "./ModalShell.svelte";
  import Button from "./Button.svelte";
  import { t } from "@lib/i18n";

  let {
    open = false,
    title = "",
    description = "",
    confirmLabel = "Confirm",
    danger = false,
    confirmDisabled = false,
    onConfirm,
    onClose,
    children,
  }: {
    open?: boolean;
    title?: string;
    description?: string;
    confirmLabel?: string;
    danger?: boolean;
    confirmDisabled?: boolean;
    onConfirm?: () => void;
    onClose: () => void;
    children?: Snippet;
  } = $props();
</script>

{#if open}
  <ModalShell {title} ariaLabel={title} {onClose} z="var(--z-modal-high)" panelClass="dialog-panel">
    <div class="content">
      {#if description}
        <p class="desc">{description}</p>
      {/if}

      {#if children}
        <div class="body">
          {@render children()}
        </div>
      {/if}

      <div class="footer">
        <Button variant="ghost" size="sm" onclick={onClose}>{t("common.cancel")}</Button>
        <Button
          variant={danger ? "danger" : "primary"}
          size="sm"
          onclick={onConfirm}
          disabled={confirmDisabled}
        >
          {confirmLabel}
        </Button>
      </div>
    </div>
  </ModalShell>
{/if}

<style>
  :global(.dialog-panel) {
    width: min(380px, calc(100vw - 40px));
  }

  .content {
    padding: 18px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .desc {
    margin: 0;
    font-size: 12px;
    line-height: 1.5;
    color: var(--dim);
  }

  .body {
    font-size: 12px;
    color: var(--dim);
    line-height: 1.5;
  }

  .footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
