<script lang="ts">
  import { X } from "lucide-svelte";
  import { t } from "@lib/i18n";
  import ModalShell from "@components/ModalShell.svelte";
  import { blobSrc } from "@lib/util/format";

  let {
    heading,
    text,
    image = null,
    subtitle = null,
    onClose,
  }: {
    heading: string;
    text: string;
    image?: string | null;
    subtitle?: string | null;
    onClose: () => void;
  } = $props();
</script>

<ModalShell ariaLabel={heading} {onClose} z="var(--z-float)" panelClass="bio-panel">
  {#snippet header()}
    <header class="head">
      <div class="head-main">
        {#if image}
          <img class="art" use:blobSrc={image} alt="" draggable="false" decoding="async" />
        {/if}
        <div class="head-copy">
          <span class="kicker mono">{heading}</span>
          {#if subtitle}
            <span class="title display">{subtitle}</span>
          {/if}
        </div>
      </div>
      <button class="icon-btn close-btn" onclick={onClose} aria-label={t("common.close")}>
        <X size={12} stroke-width={1.6} />
      </button>
    </header>
  {/snippet}

  <div class="body">
    <p class="text">{text}</p>
  </div>
</ModalShell>

<style>
  :global(.bio-panel) {
    width: min(560px, calc(100vw - 40px));
    max-height: min(76vh, 640px);
    background: var(--bg);
  }

  .head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 16px;
    padding: 16px 18px;
    border-bottom: 1px solid var(--line);
  }

  .head-main {
    display: flex;
    align-items: center;
    gap: 14px;
    min-width: 0;
  }

  .art {
    width: 56px;
    height: 56px;
    flex-shrink: 0;
    border-radius: var(--radius-sm);
    object-fit: cover;
    display: block;
    background: var(--bg-raise);
  }

  .head-copy {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .kicker {
    font-size: 9px;
    letter-spacing: 0.18em;
    text-transform: uppercase;
    color: var(--faint);
  }

  .title {
    font-size: 24px;
    line-height: 1.1;
    letter-spacing: -0.02em;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .body {
    padding: 20px 22px 24px;
    overflow-y: auto;
    min-height: 0;
  }

  .text {
    margin: 0;
    font-size: 13px;
    line-height: 1.85;
    color: var(--dim);
    white-space: pre-line;
  }

  @media (max-width: 560px) {
    .head {
      padding: 14px 16px;
    }

    .title {
      font-size: 20px;
    }

    .body {
      padding: 16px 16px 20px;
    }
  }
</style>
