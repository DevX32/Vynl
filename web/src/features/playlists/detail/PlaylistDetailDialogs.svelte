<script lang="ts">
  import ContextMenu from "@components/ContextMenu.svelte";
  import type { CtxEntry } from "@lib/ui/context-menu";
  import Dialog from "@components/Dialog.svelte";
  import ModalShell from "@components/ModalShell.svelte";
  import PlaylistEditorBody from "../PlaylistEditorBody.svelte";
  import { isCataloguePath } from "@state/playlists.svelte";
  import { t } from "@lib/i18n";
  import type { Playlist } from "@lib/api/types";

  type RemoveTarget = { title: string; path: string } | null;
  type CtxMenu = { x: number; y: number; idx: number } | null;

  type Props = {
    pl: Playlist | null;
    ctxMenu: CtxMenu;
    ctxItems: CtxEntry[];
    onCloseCtx: () => void;
    removeTarget: RemoveTarget;
    onConfirmRemove: () => void;
    onCloseRemove: () => void;
    editOpen: boolean;
    editRename: string;
    editBusy: boolean;
    coverBusy: boolean;
    covers: string[];
    confirmDeletePlaylistOpen: boolean;
    onCloseEdit: () => void;
    onSaveRename: () => void;
    onDeleteFromEdit: () => void;
    onRemoveCover: () => void;
    onCoverFile: (e: Event) => void;
    onConfirmDeletePlaylist: () => void;
    onCloseDeletePlaylist: () => void;
  };

  let {
    pl,
    ctxMenu,
    ctxItems,
    onCloseCtx,
    removeTarget,
    onConfirmRemove,
    onCloseRemove,
    editOpen,
    editRename = $bindable(),
    editBusy,
    coverBusy,
    covers,
    confirmDeletePlaylistOpen,
    onCloseEdit,
    onSaveRename,
    onDeleteFromEdit,
    onRemoveCover,
    onCoverFile,
    onConfirmDeletePlaylist,
    onCloseDeletePlaylist,
  }: Props = $props();
</script>

{#if ctxMenu}
  <ContextMenu x={ctxMenu.x} y={ctxMenu.y} onClose={onCloseCtx} items={ctxItems} />
{/if}

<Dialog
  open={removeTarget !== null}
  title={t("playlist.removeTrackTitle")}
  description={removeTarget
    ? t(
        isCataloguePath(removeTarget.path)
          ? "playlist.removeStreamBody"
          : "playlist.removeTrackBody",
        {
          title: removeTarget.title,
        },
      )
    : ""}
  confirmLabel={t("common.delete")}
  danger
  onConfirm={onConfirmRemove}
  onClose={onCloseRemove}
/>

{#if editOpen && pl}
  <ModalShell
    title={t("playlist.editPlaylist")}
    ariaLabel={t("playlist.editPlaylist")}
    onClose={onCloseEdit}
    panelClass="edit-panel"
  >
    <PlaylistEditorBody
      bind:name={editRename}
      nameId="pl-rename"
      nameLabel={t("playlists.renameTitle")}
      saveLabel={t("common.save")}
      onSave={onSaveRename}
      onDelete={onDeleteFromEdit}
      busy={editBusy || coverBusy}
      canSave={!!editRename.trim()}
      coverSrc={covers.length === 1 ? covers[0] : (pl.cover ?? null)}
      coverTiles={covers.length >= 2 ? covers : []}
      showRemove={!!pl.cover}
      {onRemoveCover}
      {onCoverFile}
    />
  </ModalShell>
{/if}

<Dialog
  open={confirmDeletePlaylistOpen && !!pl}
  title={t("playlists.deleteTitle")}
  description={pl ? t("playlists.deleteBody", { name: pl.name }) : ""}
  confirmLabel={t("common.delete")}
  danger
  confirmDisabled={editBusy}
  onConfirm={onConfirmDeletePlaylist}
  onClose={onCloseDeletePlaylist}
/>
