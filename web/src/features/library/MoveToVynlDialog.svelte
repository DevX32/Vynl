<script lang="ts">
  import { untrack } from "svelte";
  import type { Collection, StreamImportResult, ImportProgressEvent } from "@lib/api/types";
  import { vynl } from "@lib/api/vynl";
  import { friendlyVaultError } from "@lib/util/errors";
  import { t } from "@lib/i18n";
  import { toasts } from "@lib/ui/notch";
  import ModalShell from "@components/ModalShell.svelte";
  import { getCurrentPlaylists, refreshPlaylistMeta } from "@state/playlists.svelte";
  import DestinationStep from "./move-to-vynl/DestinationStep.svelte";
  import ImportingStep from "./move-to-vynl/ImportingStep.svelte";
  import LinkStep from "./move-to-vynl/LinkStep.svelte";
  import { buildStageViews, type DestTab, type Phase } from "./move-to-vynl/model";

  let {
    onClose,
    onImported,
  }: {
    onClose: () => void;
    onImported: (result: StreamImportResult) => void;
  } = $props();

  let phase = $state<Phase>("link");
  let url = $state("");
  let resolving = $state(false);
  let busy = $state(false);
  let error = $state<string | null>(null);
  let collection = $state<Collection | null>(null);
  let cancelRequested = $state(false);
  let resolveState = $state<ImportProgressEvent | null>(null);
  let matchState = $state<ImportProgressEvent | null>(null);
  let saveState = $state<ImportProgressEvent | null>(null);
  let pickingFile = $state(false);
  let briefCoverFailed = $state(false);

  let tab = $state<DestTab>("new");
  let query = $state("");
  let newName = $state("");

  const playlists = $derived(getCurrentPlaylists());

  $effect(() => {
    const off = vynl.onImportProgress((e) => {
      if (e.phase === "resolve" || e.phase === "covers") resolveState = e;
      else if (e.phase === "match") matchState = e;
      else if (e.phase === "save") saveState = e;
    });
    return () => off();
  });

  $effect(() => {
    if (phase === "destination") void refreshPlaylistMeta();
  });

  async function resolveLink(): Promise<void> {
    const raw = url.trim();
    if (!raw || resolving) return;
    resolving = true;
    error = null;
    try {
      const c = await vynl.resolve(raw);
      if (!["playlist", "album", "track"].includes(c.kind)) {
        error = t("moveToVynl.notPlaylist");
        return;
      }
      if (c.tracks.length === 0) {
        error = t("moveToVynl.empty");
        return;
      }
      enterDestination(c);
    } catch (e) {
      error = friendlyVaultError(e, t("common.couldNotOpenLink"));
    } finally {
      resolving = false;
    }
  }

  function enterDestination(c: Collection): void {
    collection = c;
    tab = "new";
    query = "";
    newName = untrack(() => c.title.trim());
    briefCoverFailed = false;
    phase = "destination";
  }

  async function pickM3u(): Promise<void> {
    if (pickingFile || resolving) return;
    pickingFile = true;
    error = null;
    try {
      const c = await vynl.pickM3uCollection();
      if (!c) return;
      if (c.tracks.length === 0) {
        error = t("moveToVynl.empty");
        return;
      }
      enterDestination(c);
    } catch (e) {
      error = friendlyVaultError(e, t("common.couldNotOpenLink"));
    } finally {
      pickingFile = false;
    }
  }

  async function doImport(
    playlistId: string | null,
    playlistName: string | null,
    source: Collection = collection!,
  ): Promise<void> {
    if (!source || busy) return;
    busy = true;
    error = null;
    phase = "importing";
    cancelRequested = false;
    matchState = null;
    saveState = null;
    try {
      const result = await vynl.importStreamPlaylist(source, playlistId, playlistName);
      onImported(result);
    } catch (e) {
      if (!cancelRequested) {
        const message = friendlyVaultError(e, t("moveToVynl.importFailed"));
        toasts.error(message);
        console.warn("stream playlist import failed:", e);
      }
      busy = false;
      phase = "destination";
    }
  }

  async function cancelImport(): Promise<void> {
    if (cancelRequested) return;
    cancelRequested = true;
    try {
      await vynl.cancelStreamImport();
    } catch {
      cancelRequested = false;
    }
  }

  function backToLink(): void {
    phase = "link";
    error = null;
    collection = null;
    resolveState = null;
    matchState = null;
    saveState = null;
    cancelRequested = false;
  }

  const stageViews = $derived.by(() =>
    buildStageViews({
      phase,
      resolving,
      tracks: collection?.tracks.length ?? 0,
      resolved: collection !== null,
      resolveState,
      matchState,
      saveState,
    }),
  );
</script>

<ModalShell
  title={t("common.moveToVynl")}
  ariaLabel={t("common.moveToVynl")}
  {onClose}
  onEscape={() => {
    if (phase === "importing") void cancelImport();
    else onClose();
  }}
  closeDisabled={phase === "importing"}
  closeOnBackdrop={false}
  z="var(--z-float)"
  panelClass="move-vynl-panel"
>
  {#if phase === "importing"}
    <ImportingStep
      {collection}
      stages={stageViews}
      {cancelRequested}
      bind:coverFailed={briefCoverFailed}
      onCancel={() => void cancelImport()}
    />
  {:else if phase === "destination" && collection}
    <DestinationStep
      {collection}
      {playlists}
      {busy}
      bind:tab
      bind:query
      bind:newName
      bind:coverFailed={briefCoverFailed}
      onImport={(playlistId, playlistName) => void doImport(playlistId, playlistName)}
      onBack={backToLink}
      {onClose}
    />
  {:else}
    <LinkStep
      bind:url
      {resolving}
      {pickingFile}
      {error}
      stages={stageViews}
      onResolve={() => void resolveLink()}
      onPickM3u={() => void pickM3u()}
      {onClose}
    />
  {/if}
</ModalShell>

<style>
  :global(.move-vynl-panel) {
    width: 400px;
    max-width: calc(100vw - 48px);
    max-height: calc(100vh - 48px);
    background: var(--surface);
    border-color: var(--line-strong);
  }
</style>
