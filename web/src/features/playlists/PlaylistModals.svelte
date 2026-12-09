<script lang="ts">
  import { untrack } from "svelte";
  import { Disc3, Image, ImageOff } from "lucide-svelte";
  import { vynl } from "@lib/api/vynl";
  import { t } from "@lib/i18n";
  import { toasts } from "@lib/ui/notch";
  import { blobSrc } from "@lib/util/format";
  import { normalizeCoverImage } from "@lib/media/cover-image";
  import {
    createPlaylist,
    deletePlaylist,
    renamePlaylist,
    selectPlaylist,
    setPlaylistCover,
  } from "@state/playlists.svelte";
  import Dialog from "@components/Dialog.svelte";
  import ModalShell from "@components/ModalShell.svelte";
  import Button from "@components/Button.svelte";

  let {
    createOpen = $bindable(false),
    editTarget = $bindable(null),
    onnavigate,
  }: {
    createOpen: boolean;
    editTarget: { id: string; name: string; cover: string | null } | null;
    onnavigate: (page: "playlist") => void;
  } = $props();

  let createBusy = $state(false);
  let createVal = $state("");
  let createCoverFile = $state<File | null>(null);
  let createCoverPreview = $state<string | null>(null);
  let createCoverInput: HTMLInputElement | undefined = $state();

  let editRename = $state("");
  let editBusy = $state(false);
  let editDeleteConfirm = $state(false);
  let editCoverInput: HTMLInputElement | undefined = $state();

  $effect(() => {
    if (createOpen) {
      createVal = "";
      untrack(() => removeCreateCover());
    }
  });

  $effect(() => {
    if (editTarget) {
      editRename = editTarget.name;
      editDeleteConfirm = false;
    }
  });

  function pickCreateCover(): void {
    createCoverInput?.click();
  }

  async function onCreateCoverFile(e: Event): Promise<void> {
    const input = e.target as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    if (createCoverPreview) URL.revokeObjectURL(createCoverPreview);
    createCoverFile = file;
    createCoverPreview = URL.createObjectURL(file);
  }

  function removeCreateCover(): void {
    if (createCoverPreview) URL.revokeObjectURL(createCoverPreview);
    createCoverFile = null;
    createCoverPreview = null;
  }

  async function confirmCreatePlaylist(): Promise<void> {
    if (createBusy || !createVal.trim()) return;
    createBusy = true;
    const name = createVal.trim();
    const coverFile = createCoverFile;
    const coverPreview = createCoverPreview;
    createOpen = false;
    try {
      const pl = await createPlaylist(name);
      if (coverFile) {
        try {
          const { ext, data } = await normalizeCoverImage(coverFile);
          const savedPath = await vynl.savePlaylistCover(pl.id, ext, data);
          await setPlaylistCover(pl.id, savedPath);
        } catch (err) {
          console.warn("set playlist cover failed:", err);
          toasts.error(t("playlist.coverFailed"));
        }
      }
      await selectPlaylist(pl.id);
      onnavigate("playlist");
    } catch (err) {
      console.warn("create playlist failed:", err);
      toasts.error(t("playlists.createFailed"));
    } finally {
      createBusy = false;
      createCoverFile = null;
      if (coverPreview) URL.revokeObjectURL(coverPreview);
      createCoverPreview = null;
    }
  }

  function pickEditCover(): void {
    editCoverInput?.click();
  }

  async function onEditCoverFile(e: Event): Promise<void> {
    const input = e.target as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file || !editTarget || editBusy) return;
    const target = editTarget;
    editBusy = true;
    try {
      const { ext, data } = await normalizeCoverImage(file);
      const savedPath = await vynl.savePlaylistCover(target.id, ext, data);
      await setPlaylistCover(target.id, savedPath);
      if (editTarget?.id === target.id) {
        editTarget = { ...editTarget, cover: savedPath };
      }
    } catch (err) {
      console.warn("set playlist cover failed:", err);
      toasts.error(t("playlist.coverFailed"));
    } finally {
      editBusy = false;
    }
  }

  async function saveEditRename(): Promise<void> {
    if (!editTarget || editBusy) return;
    const next = editRename.trim();
    if (!next || next === editTarget.name) {
      editTarget = null;
      return;
    }
    editBusy = true;
    try {
      await renamePlaylist(editTarget.id, next);
      editTarget = null;
    } catch (err) {
      console.warn("rename playlist failed:", err);
      toasts.error(t("playlist.renameFailed"));
    } finally {
      editBusy = false;
    }
  }

  async function removeEditCover(): Promise<void> {
    if (!editTarget || editBusy) return;
    editBusy = true;
    try {
      await setPlaylistCover(editTarget.id, null);
      editTarget = { ...editTarget, cover: null };
    } catch (err) {
      console.warn("remove playlist cover failed:", err);
      toasts.error(t("playlist.coverFailed"));
    } finally {
      editBusy = false;
    }
  }

  async function confirmEditDeletePlaylist(): Promise<void> {
    if (!editTarget || editBusy) return;
    editBusy = true;
    try {
      await deletePlaylist(editTarget.id);
      editDeleteConfirm = false;
      editTarget = null;
    } catch (err) {
      console.warn("delete playlist failed:", err);
      toasts.error(t("playlists.deleteFailed"));
    } finally {
      editBusy = false;
    }
  }
</script>

{#if createOpen}
  <ModalShell title={t("common.newPlaylistTitle")} ariaLabel={t("common.newPlaylistTitle")} onClose={() => (createOpen = false)} closeDisabled={createBusy} panelClass="edit-panel">
    <div class="modal-body">
      <div class="edit-hero">
        <div class="edit-cover">
          {#if createCoverPreview}
            <img class="edit-cover-img" src={createCoverPreview} alt="" draggable="false" />
          {:else}
            <div class="edit-cover-placeholder">
              <Disc3 size={24} stroke-width={1} />
            </div>
          {/if}
          <div class="edit-cover-overlay">
            <button
              class="cover-action"
              onclick={pickCreateCover}
              aria-label={t("playlist.changeCover")}
            >
              <Image size={14} stroke-width={1.5} />
            </button>
            {#if createCoverPreview}
              <button
                class="cover-action"
                onclick={removeCreateCover}
                aria-label={t("playlist.removeCover")}
              >
                <ImageOff size={14} stroke-width={1.5} />
              </button>
            {/if}
          </div>
        </div>
        <div class="edit-field">
          <label class="edit-label" for="pl-create-name">
            {t("playlists.newDesc")}
          </label>
          <input
            id="pl-create-name"
            class="dlg-input"
            type="text"
            bind:value={createVal}
            spellcheck={false}
            onkeydown={(e) => {
              if (e.key === "Enter") void confirmCreatePlaylist();
            }}
          />
          <div class="btn-full">
            <Button variant="primary" onclick={() => void confirmCreatePlaylist()} disabled={createBusy || !createVal.trim()}>
              {t("common.create")}
            </Button>
          </div>
        </div>
      </div>
      <input
        bind:this={createCoverInput}
        type="file"
        accept="image/*"
        class="cover-file-input"
        onchange={onCreateCoverFile}
      />
    </div>
  </ModalShell>
{/if}

{#if editTarget}
  <ModalShell title={t("playlist.editPlaylist")} ariaLabel={t("playlist.editPlaylist")} onClose={() => (editTarget = null)} closeDisabled={editBusy} panelClass="edit-panel">
    <div class="modal-body">
      <div class="edit-hero">
        <div class="edit-cover">
          {#if editTarget.cover}
            <img
              class="edit-cover-img"
              use:blobSrc={editTarget.cover}
              alt=""
              loading="lazy"
              draggable="false"
            />
          {:else}
            <div class="edit-cover-placeholder">
              <Disc3 size={24} stroke-width={1} />
            </div>
          {/if}
          <div class="edit-cover-overlay">
            <button
              class="cover-action"
              onclick={pickEditCover}
              disabled={editBusy}
              aria-label={t("playlist.changeCover")}
            >
              <Image size={14} stroke-width={1.5} />
            </button>
            {#if editTarget.cover}
              <button
                class="cover-action"
                onclick={() => void removeEditCover()}
                disabled={editBusy}
                aria-label={t("playlist.removeCover")}
              >
                <ImageOff size={14} stroke-width={1.5} />
              </button>
            {/if}
          </div>
        </div>
        <div class="edit-field">
          <label class="edit-label" for="pl-rename-side">
            {t("playlists.renameTitle")}
          </label>
          <div class="edit-row">
            <input
              id="pl-rename-side"
              class="dlg-input"
              type="text"
              bind:value={editRename}
              spellcheck={false}
              onkeydown={(e) => {
                if (e.key === "Enter") void saveEditRename();
              }}
            />
            <Button variant="primary" onclick={() => void saveEditRename()} disabled={editBusy || !editRename.trim()}>
              {t("common.save")}
            </Button>
          </div>
          <div class="btn-full">
            <Button variant="danger" onclick={() => (editDeleteConfirm = true)} disabled={editBusy}>
              {t("playlists.deleteTitle")}
            </Button>
          </div>
        </div>
      </div>
      <input
        bind:this={editCoverInput}
        type="file"
        accept="image/*"
        class="cover-file-input"
        onchange={onEditCoverFile}
      />
    </div>
  </ModalShell>
{/if}

<Dialog
  open={editDeleteConfirm && !!editTarget}
  title={t("playlists.deleteTitle")}
  description={editTarget ? t("playlists.deleteBody", { name: editTarget.name }) : ""}
  confirmLabel={t("common.delete")}
  danger
  confirmDisabled={editBusy}
  onConfirm={() => void confirmEditDeletePlaylist()}
  onClose={() => {
    if (!editBusy) editDeleteConfirm = false;
  }}
/>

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
