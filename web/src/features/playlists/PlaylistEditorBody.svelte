<script lang="ts">
  import { Disc3, Image, ImageOff } from "lucide-svelte";
  import { t } from "@lib/i18n";
  import { blobSrc } from "@lib/util/format";
  import Button from "@components/Button.svelte";

  let {
    name = $bindable(""),
    nameId,
    nameLabel,
    namePlaceholder = "",
    saveLabel,
    onSave,
    onDelete,
    busy = false,
    canSave = true,
    coverSrc = null,
    coverPreview = null,
    coverTiles = [],
    showRemove = false,
    onRemoveCover,
    onCoverFile,
  }: {
    name: string;
    nameId: string;
    nameLabel: string;
    namePlaceholder?: string;
    saveLabel: string;
    onSave: () => void;
    onDelete?: () => void;
    busy?: boolean;
    canSave?: boolean;
    coverSrc?: string | null;
    coverPreview?: string | null;
    coverTiles?: string[];
    showRemove?: boolean;
    onRemoveCover: () => void;
    onCoverFile: (e: Event) => void;
  } = $props();

  let coverInput = $state<HTMLInputElement>();
</script>

<div class="modal-body">
  <div class="edit-hero">
    <div class="edit-cover">
      {#if coverPreview}
        <img class="edit-cover-img" src={coverPreview} alt="" draggable="false" />
      {:else if coverTiles.length >= 2}
        <div class="edit-cover-grid">
          {#each coverTiles as c (c)}
            <img class="edit-cover-tile" use:blobSrc={c} alt="" loading="lazy" draggable="false" />
          {/each}
          {#each Array(Math.max(0, 4 - coverTiles.length)) as _}
            <div class="edit-cover-tile edit-cover-empty"></div>
          {/each}
        </div>
      {:else if coverSrc || coverTiles.length === 1}
        <img
          class="edit-cover-img"
          use:blobSrc={coverSrc ?? coverTiles[0] ?? null}
          alt=""
          loading="lazy"
          draggable="false"
        />
      {:else}
        <div class="edit-cover-placeholder"><Disc3 size={24} stroke-width={1} /></div>
      {/if}
      <div class="edit-cover-overlay">
        <button
          class="cover-action"
          onclick={() => coverInput?.click()}
          disabled={busy}
          aria-label={t("playlist.changeCover")}
        >
          <Image size={14} stroke-width={1.5} />
        </button>
        {#if showRemove}
          <button
            class="cover-action"
            onclick={onRemoveCover}
            disabled={busy}
            aria-label={t("playlist.removeCover")}
          >
            <ImageOff size={14} stroke-width={1.5} />
          </button>
        {/if}
      </div>
    </div>
    <div class="edit-field">
      <label class="edit-label" for={nameId}>{nameLabel}</label>
      {#if onDelete}
        <div class="edit-row">
          <input
            id={nameId}
            class="dlg-input"
            type="text"
            bind:value={name}
            placeholder={namePlaceholder}
            spellcheck={false}
            onkeydown={(e) => {
              if (e.key === "Enter") onSave();
            }}
          />
          <Button variant="primary" onclick={onSave} disabled={busy || !canSave}>
            {saveLabel}
          </Button>
        </div>
        <div class="btn-full">
          <Button variant="danger" onclick={onDelete} disabled={busy}>
            {t("playlists.deleteTitle")}
          </Button>
        </div>
      {:else}
        <input
          id={nameId}
          class="dlg-input"
          type="text"
          bind:value={name}
          placeholder={namePlaceholder}
          spellcheck={false}
          onkeydown={(e) => {
            if (e.key === "Enter") onSave();
          }}
        />
        <div class="btn-full">
          <Button variant="primary" onclick={onSave} disabled={busy || !canSave}>
            {saveLabel}
          </Button>
        </div>
      {/if}
    </div>
  </div>
  <input
    bind:this={coverInput}
    type="file"
    accept="image/*"
    class="cover-file-input"
    onchange={onCoverFile}
  />
</div>

<style>
  :global(.edit-panel) {
    background: var(--surface);
    border: 1px solid var(--line-strong);
    width: min(420px, 100%);
    box-shadow:
      0 24px 64px rgba(0, 0, 0, 0.55),
      inset 0 1px 0 rgba(255, 255, 255, 0.03);
  }

  .modal-body {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 16px;
  }

  .edit-hero {
    display: flex;
    gap: 12px;
    align-items: center;
  }

  .edit-cover {
    position: relative;
    width: 112px;
    height: 112px;
    flex: 0 0 112px;
    border-radius: var(--radius-sm);
    overflow: hidden;
    background: var(--bg-raise);
    border: 1px solid var(--line);
  }

  .edit-cover-img,
  .edit-cover-placeholder {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .edit-cover-placeholder {
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--faint);
  }

  .edit-cover-grid {
    width: 100%;
    height: 100%;
    display: grid;
    grid-template-columns: 1fr 1fr;
    grid-template-rows: 1fr 1fr;
  }

  .edit-cover-tile {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .edit-cover-empty {
    background: var(--bg-raise);
  }

  .edit-cover-overlay {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 8px;
    background: rgba(0, 0, 0, 0.42);
    opacity: 0;
    transition: opacity 0.14s ease;
  }

  .edit-cover:hover .edit-cover-overlay,
  .edit-cover:focus-within .edit-cover-overlay {
    opacity: 1;
  }

  @media (hover: none) {
    .edit-cover-overlay {
      opacity: 1;
    }
  }

  .cover-action {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 30px;
    height: 30px;
    border: 1px solid rgba(255, 255, 255, 0.14);
    border-radius: var(--radius-sm);
    background: rgba(18, 18, 18, 0.5);
    color: #fff;
    cursor: pointer;
    backdrop-filter: blur(6px);
  }

  .cover-action:hover:not(:disabled) {
    background: rgba(18, 18, 18, 0.72);
  }

  .cover-action:disabled {
    opacity: 0.45;
    cursor: default;
  }

  .edit-hero .edit-field {
    flex: 1;
    min-width: 0;
  }

  .edit-field {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .edit-label {
    font-size: 11px;
    color: var(--dim);
    letter-spacing: 0.05em;
    text-transform: uppercase;
  }

  .edit-row {
    display: flex;
    gap: 8px;
    align-items: center;
  }

  .edit-row .dlg-input {
    flex: 1;
    min-width: 0;
  }

  .btn-full :global(.btn) {
    width: 100%;
  }

  .cover-file-input {
    display: none;
  }
</style>
