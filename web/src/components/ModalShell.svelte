<script lang="ts">
  import type { Snippet } from "svelte";
  import { fade, fly } from "svelte/transition";
  import { cubicIn, cubicOut } from "svelte/easing";
  import { X } from "lucide-svelte";
  import { t } from "@lib/i18n";
  import { focusTrap } from "@lib/actions/focus-trap";

  let {
    title,
    ariaLabel = title,
    onClose,
    onEscape,
    closeDisabled = false,
    closeOnBackdrop = true,
    showClose = true,
    z = "var(--z-modal)",
    panelClass = "",
    header,
    children,
  }: {
    title?: string;
    ariaLabel?: string;
    onClose: () => void;
    onEscape?: () => void;
    closeDisabled?: boolean;
    closeOnBackdrop?: boolean;
    showClose?: boolean;
    z?: string;
    panelClass?: string;
    header?: Snippet;
    children: Snippet;
  } = $props();

  function close(): void {
    if (!closeDisabled) onClose();
  }

  function onKeydown(e: KeyboardEvent): void {
    if (e.key === "Escape" && !e.defaultPrevented) {
      e.preventDefault();
      e.stopPropagation();
      (onEscape ?? close)();
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

<!-- svelte-ignore a11y_click_events_have_key_events a11y_no_static_element_interactions -->
<div
  class="overlay"
  role="presentation"
  style:z-index={z}
  transition:fade={{ duration: 150 }}
  onclick={() => closeOnBackdrop && close()}
>
  <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_static_element_interactions -->
  <div
    class="panel {panelClass}"
    role="dialog"
    aria-modal="true"
    aria-label={ariaLabel}
    tabindex="-1"
    in:fly={{ y: 8, duration: 180, easing: cubicOut }}
    out:fly={{ y: 8, duration: 140, easing: cubicIn }}
    onclick={(e) => e.stopPropagation()}
    use:focusTrap
  >
    {#if header}
      {@render header()}
    {:else if title}
      <div class="head">
        <span class="title display">{title}</span>
        {#if showClose}
          <button
            class="icon-btn close-btn diamond small"
            onclick={close}
            disabled={closeDisabled}
            aria-label={t("common.close")}
          >
            <X size={12} stroke-width={1.6} />
          </button>
        {/if}
      </div>
    {/if}
    {@render children()}
  </div>
</div>

<style>
  .overlay {
    position: fixed;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--overlay-bg);
    backdrop-filter: blur(var(--overlay-blur));
  }

  .panel {
    background: var(--bg-raise);
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
    max-width: calc(100vw - 40px);
    max-height: 85vh;
    overflow: hidden;
    display: flex;
    flex-direction: column;
    box-shadow: var(--shadow-lg);
    outline: none;
  }

  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 14px 18px;
    border-bottom: 1px solid var(--line);
    flex-shrink: 0;
  }

  .title {
    font-size: 16px;
    font-weight: 600;
  }
</style>
