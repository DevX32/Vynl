<script lang="ts">
  import { X } from "lucide-svelte";
  import { t } from "@lib/i18n";
  import { cardStyles, type CardStyle } from "./recapCardTypes";

  let {
    busy,
    preview,
    style,
    onClose,
    onPickStyle,
    onSave,
  }: {
    busy: boolean;
    preview: string | null;
    style: CardStyle;
    onClose: () => void;
    onPickStyle: (style: CardStyle) => void;
    onSave: () => void;
  } = $props();
</script>

<div class="share" role="dialog" aria-modal="true" aria-label={t("stats.shareCta")}>
  <div class="share-stage">
    <div class="share-frame" class:busy>
      {#if preview}
        <img src={preview} alt={t("stats.shareAlt")} />
      {/if}
      {#if busy}
        <span class="share-rendering mono">{t("stats.rendering")}</span>
      {/if}
    </div>
  </div>
  <aside class="share-side">
    <button class="share-close close-btn icon-btn" onclick={onClose} aria-label={t("common.close")}>
      <X size={12} stroke-width={1.6} />
    </button>
    <p class="share-eyebrow mono">{t("stats.shareYourYear")}</p>
    <h2 class="share-heading display">{t("stats.shareHeading")}</h2>
    <p class="share-copy">{t("stats.shareCopy")}</p>
    <div class="share-formats">
      {#each cardStyles as s}
        <button
          class="format"
          class:active={style === s.id}
          onclick={() => void onPickStyle(s.id)}
          aria-label={t(s.labelKey)}
        >
          <span class="format-shape {s.id}" aria-hidden="true">
            {#if s.id === "type"}Aa{/if}
          </span>
          <span class="format-label">{t(s.labelKey)}</span>
          <span class="format-note mono">{t(s.noteKey)}</span>
        </button>
      {/each}
    </div>
    <button class="share-save" onclick={() => void onSave()} disabled={busy}>
      {busy ? t("stats.renderingNow") : t("stats.saveImage")}
    </button>
  </aside>
</div>

<style>
  .share {
    position: absolute;
    inset: 0;
    z-index: 20;
    display: grid;
    grid-template-columns: minmax(0, 1fr) 340px;
    grid-template-rows: minmax(0, 1fr);
    overflow: hidden;
    background: rgba(8, 8, 10, 0.9);
    backdrop-filter: blur(14px);
    animation: share-in 0.28s ease both;
  }
  @keyframes share-in {
    from {
      opacity: 0;
    }
    to {
      opacity: 1;
    }
  }
  .share-stage {
    display: flex;
    align-items: center;
    justify-content: center;
    min-width: 0;
    min-height: 0;
    padding: 40px;
    overflow: hidden;
  }
  .share-frame {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 100%;
    height: 100%;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
  }
  .share-frame img {
    display: block;
    width: auto;
    height: auto;
    max-width: 100%;
    max-height: 100%;
    object-fit: contain;
    border-radius: 2px;
    outline: 1px solid rgba(255, 255, 255, 0.08);
    transition: opacity 0.2s ease;
  }
  .share-frame.busy img {
    opacity: 0.35;
  }
  .share-rendering {
    position: absolute;
    font-size: 10px;
    letter-spacing: 0.2em;
    text-transform: uppercase;
    color: var(--faint);
  }
  .share-side {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-height: 0;
    padding: 72px 36px 36px;
    border-left: 1px solid var(--line-strong);
    background: rgba(14, 14, 16, 0.6);
    overflow-y: auto;
  }
  .share-close {
    position: absolute;
    top: 24px;
    right: 24px;
    cursor: pointer;
  }
  .share-eyebrow {
    margin: 0;
    color: var(--accent);
    font-size: 10px;
    letter-spacing: 0.24em;
    text-transform: uppercase;
  }
  .share-heading {
    margin: 0;
    font-size: 30px;
    line-height: 1.02;
    letter-spacing: -0.02em;
  }
  .share-copy {
    margin: 0 0 8px;
    color: var(--dim);
    font-size: 13px;
    line-height: 1.55;
  }
  .share-formats {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .format {
    display: grid;
    grid-template-columns: 36px minmax(0, 1fr) auto;
    align-items: center;
    gap: 12px;
    padding: 12px 14px;
    background: transparent;
    border: 1px solid var(--line);
    border-radius: var(--radius-md);
    color: var(--text);
    text-align: left;
    cursor: pointer;
    transition:
      border-color 0.18s ease,
      background 0.18s ease;
  }
  .format:hover {
    border-color: var(--line-strong);
    background: var(--surface);
  }
  .format.active {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 8%, transparent);
  }
  .format-shape {
    position: relative;
    display: grid;
    place-items: center;
    justify-self: center;
    color: var(--dim);
    border: 1px solid currentColor;
    border-radius: 2px;
  }
  .format.active .format-shape {
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 12%, transparent);
  }
  .format-shape.sleeve {
    width: 24px;
    height: 24px;
  }
  .format-shape.sleeve::after {
    content: "";
    width: 11px;
    height: 11px;
    border: 1px solid currentColor;
    border-radius: 50%;
  }
  .format-shape.ticket {
    width: 28px;
    height: 18px;
    border-radius: 3px;
  }
  .format-shape.ticket::after {
    content: "";
    position: absolute;
    top: 2px;
    bottom: 2px;
    left: 9px;
    border-left: 1px dashed currentColor;
  }
  .format-shape.type {
    width: 24px;
    height: 24px;
    border: none;
    font-family: var(--font-serif);
    font-size: 19px;
    line-height: 1;
  }
  .format-shape.cover {
    width: 20px;
    height: 26px;
  }
  .format-shape.cover::after {
    content: "";
    position: absolute;
    inset: 0;
    background: currentColor;
    clip-path: polygon(0 0, 100% 0, 0 100%);
    opacity: 0.5;
  }
  .format-shape.index {
    width: 20px;
    height: 26px;
  }
  .format-shape.index::after {
    content: "";
    position: absolute;
    inset: 3px;
    background: repeating-linear-gradient(to bottom, currentColor 0 1px, transparent 1px 4px);
    opacity: 0.55;
  }
  .format-label {
    font-size: 13px;
  }
  .format-note {
    font-size: 10px;
    letter-spacing: 0.06em;
    color: var(--faint);
  }
  .share-save {
    margin-top: auto;
    padding: 15px 18px;
    background: var(--accent);
    color: #0e0e10;
    border: none;
    border-radius: var(--radius-md);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.16em;
    text-transform: uppercase;
    cursor: pointer;
    transition:
      filter 0.2s ease,
      transform 0.15s ease;
  }
  .share-save:hover {
    filter: brightness(1.1);
  }
  .share-save:active {
    transform: scale(0.99);
  }
  .share-save:disabled {
    opacity: 0.55;
    cursor: default;
  }
  @media (max-width: 860px) {
    .share {
      grid-template-columns: 1fr;
      grid-template-rows: minmax(0, 1fr) auto;
    }
    .share-stage {
      padding: 60px 20px 20px;
    }
    .share-side {
      gap: 10px;
      padding: 18px 20px 20px;
      border-left: none;
      border-top: 1px solid var(--line-strong);
    }
    .share-eyebrow,
    .share-heading,
    .share-copy {
      display: none;
    }
    .share-formats {
      display: grid;
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }
    .format {
      flex: 1;
      grid-template-columns: 1fr;
      justify-items: center;
      gap: 6px;
      padding: 10px;
    }
    .format-note {
      display: none;
    }
    .share-close {
      top: 16px;
      right: 16px;
    }
    .share-save {
      margin-top: 0;
    }
  }
</style>
