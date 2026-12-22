<script lang="ts">
  import { untrack } from "svelte";
  import { vynl } from "@lib/api/vynl";
  import { t } from "@lib/i18n";
  import { toasts } from "@lib/ui/notch";
  import { normalizeCoverImage } from "@lib/media/cover-image";
  import PlaylistEditorBody from "./PlaylistEditorBody.svelte";
  import {
    createPlaylist,
    deletePlaylist,
    renamePlaylist,
    setPlaylistCover,
  } from "@state/playlists.svelte";
  import Dialog from "@components/Dialog.svelte";
  import ModalShell from "@components/ModalShell.svelte";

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

  let editRename = $state("");
  let editBusy = $state(false);
  let editDeleteTarget = $state<{ id: string; name: string; cover: string | null } | null>(null);

  $effect(() => {
    if (createOpen) {
      createVal = "";
      untrack(() => removeCreateCover());
    }
  });

  $effect(() => {
    if (editTarget) {
      editRename = editTarget.name;
      editDeleteTarget = null;
    }
  });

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
      onnavigate("playlist");
    } catch (err) {
      console.warn("create playlist failed:", err);
      const msg = err instanceof Error ? err.message : String(err);
      toasts.error(
        msg.includes("already exists") ? t("playlists.nameExists") : t("playlists.createFailed"),
      );
    } finally {
      createBusy = false;
      createCoverFile = null;
      if (coverPreview) URL.revokeObjectURL(coverPreview);
      createCoverPreview = null;
    }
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
      const msg = err instanceof Error ? err.message : String(err);
      toasts.error(
        msg.includes("already exists") ? t("playlists.nameExists") : t("playlist.renameFailed"),
      );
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
    if (!editDeleteTarget || editBusy) return;
    editBusy = true;
    try {
      await deletePlaylist(editDeleteTarget.id);
      editDeleteTarget = null;
    } catch (err) {
      console.warn("delete playlist failed:", err);
      toasts.error(t("playlists.deleteFailed"));
    } finally {
      editBusy = false;
    }
  }
</script>

{#if createOpen}
  <ModalShell
    title={t("common.newPlaylistTitle")}
    ariaLabel={t("common.newPlaylistTitle")}
    onClose={() => (createOpen = false)}
    closeDisabled={createBusy}
    panelClass="edit-panel"
  >
    <PlaylistEditorBody
      bind:name={createVal}
      nameId="pl-create-name"
      nameLabel={t("playlists.newDesc")}
      saveLabel={t("common.create")}
      onSave={() => void confirmCreatePlaylist()}
      busy={createBusy}
      canSave={!!createVal.trim()}
      coverPreview={createCoverPreview}
      showRemove={!!createCoverPreview}
      onRemoveCover={removeCreateCover}
      onCoverFile={onCreateCoverFile}
    />
  </ModalShell>
{/if}

{#if editTarget}
  <ModalShell
    title={t("playlist.editPlaylist")}
    ariaLabel={t("playlist.editPlaylist")}
    onClose={() => (editTarget = null)}
    closeDisabled={editBusy}
    panelClass="edit-panel"
  >
    <PlaylistEditorBody
      bind:name={editRename}
      nameId="pl-rename-side"
      nameLabel={t("playlists.renameTitle")}
      saveLabel={t("common.save")}
      onSave={() => void saveEditRename()}
      onDelete={() => {
        editDeleteTarget = editTarget;
        editTarget = null;
      }}
      busy={editBusy}
      canSave={!!editRename.trim()}
      coverSrc={editTarget.cover}
      showRemove={!!editTarget.cover}
      onRemoveCover={() => void removeEditCover()}
      onCoverFile={onEditCoverFile}
    />
  </ModalShell>
{/if}

<Dialog
  open={!!editDeleteTarget}
  title={t("playlists.deleteTitle")}
  description={editDeleteTarget ? t("playlists.deleteBody", { name: editDeleteTarget.name }) : ""}
  confirmLabel={t("common.delete")}
  danger
  confirmDisabled={editBusy}
  onConfirm={() => void confirmEditDeletePlaylist()}
  onClose={() => {
    if (!editBusy) editDeleteTarget = null;
  }}
/>
