<script lang="ts">
  import { X } from "lucide-svelte";
  import { t } from "@lib/i18n";
  import ModalShell from "@components/ModalShell.svelte";
  import { splitWikiAttribution, blobSrc } from "@lib/util/format";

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

  const wiki = $derived(splitWikiAttribution(text));
</script>

<ModalShell ariaLabel={heading} onClose={onClose} z="var(--z-float)" panelClass="bio-panel">
  {#snippet header()}
    <header class="head">
      {#if image}
        <img class="head-image" use:blobSrc={image} alt="" draggable="false" decoding="async" />
      {/if}
      <div class="head-text">
        <span class="head-kicker mono">{heading}</span>
        {#if subtitle}
          <span class="head-title">{subtitle}</span>
        {/if}
      </div>
      <button class="icon-btn close-btn" onclick={onClose} aria-label={t("common.close")}>
        <X size={12} stroke-width={1.6} />
      </button>
    </header>
  {/snippet}

  <div class="body">
    <p class="text">{wiki.body}</p>
    {#if wiki.attribution}
      <span class="source mono">{wiki.attribution}</span>
    {/if}
  </div>
</ModalShell>

<style>
  :global(.bio-panel) {
    width: 480px;
    max-width: calc(100vw - 48px);
    max-height: min(70vh, 560px);
    background: var(--surface);
  }

  .head {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 14px 16px;
    border-bottom: 1px solid var(--line);
    flex-shrink: 0;
  }

  .head-image {
    width: 44px;
    height: 44px;
    flex-shrink: 0;
    border-radius: var(--radius-sm);
    object-fit: cover;
    display: block;
    background: var(--bg-raise);
    box-shadow: var(--shadow-sm);
  }

  .head-text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .head-kicker {
    font-size: 9px;
    letter-spacing: 0.1em;
    text-transform: uppercase;
    color: var(--faint);
  }

  .head-title {
    font-size: 14px;
    font-weight: 500;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .body {
    padding: 18px 20px 20px;
    overflow-y: auto;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .text {
    margin: 0;
    font-size: 13px;
    line-height: 1.75;
    color: var(--dim);
    white-space: pre-line;
  }

  .source {
    font-size: 10px;
    color: var(--faint);
    letter-spacing: 0.02em;
  }
</style>
