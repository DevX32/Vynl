import {
  addToPlaylist,
  deletePlaylist,
  moveInPlaylist,
  normPath,
  removeFromPlaylist,
  renamePlaylist,
  selectPlaylist,
  setPlaylistCover,
} from "@state/playlists.svelte";
import { refreshAfterCatalogueSave } from "@state/catalogue.svelte";
import { normalizeCoverImage } from "@lib/media/cover-image";
import { toasts } from "@lib/ui/notch";
import { setNotchProgress, clearNotchProgress } from "@lib/ui/notchProgress";
import { vynl } from "@lib/api/vynl";
import { t, tp } from "@lib/i18n";
import { setFailedTracks } from "@state/failed-imports.svelte";
import type { Collection, Playlist } from "@lib/api/types";
import type { LibraryTrack } from "@lib/api/types";

export type FailedTrack = { title: string; artist: string };

export async function retryFailedTracks(opts: {
  pl: Playlist;
  failedTracks: FailedTrack[];
  onDone: (unmatched: FailedTrack[]) => void;
}): Promise<void> {
  const { pl, failedTracks, onDone } = opts;
  const collection: Collection = {
    kind: "playlist",
    id: pl.id,
    title: pl.name,
    cover: pl.cover ?? null,
    tracks: failedTracks.map((f, i) => ({
      id: `failed:${i}`,
      title: f.title,
      artist: f.artist,
      album: "",
      year: null,
      duration: null,
      cover: null,
      trackNumber: null,
      url: "",
    })),
  };
  const result = await vynl.importStreamPlaylist(collection, pl.id, null);
  setFailedTracks(pl.id, result.unmatched);
  await refreshAfterCatalogueSave();
  onDone(result.unmatched);
  if (result.unmatched.length === 0) {
    toasts.success(t("moveToVynl.done", { n: result.matched, name: pl.name }));
  } else {
    toasts.warning(t("moveToVynl.partialShort", { missed: result.unmatched.length }));
  }
}

export async function addPathsToPlaylist(opts: { pl: Playlist; paths: string[] }): Promise<void> {
  const { pl, paths } = opts;
  setNotchProgress({ active: true, mode: "add", done: paths.length, total: paths.length });
  try {
    await addToPlaylist(pl.id, paths);
    toasts.success(tp("library.addedToPlaylist", paths.length, { n: paths.length, name: pl.name }));
  } finally {
    clearNotchProgress();
  }
}

export async function downloadTracksToPlaylist(opts: {
  pl: Playlist;
  tracks: {
    id: string;
    title: string;
    artist: string;
    artists: { name: string; id: string | null }[];
    album: { name: string; id: string | null } | null;
    duration: number | null;
    cover: string | null;
    explicit: boolean;
  }[];
}): Promise<boolean> {
  const { pl, tracks } = opts;
  setNotchProgress({ active: true, mode: "download", done: 0, total: tracks.length });
  const off = vynl.onDownloadEvent((e) => {
    if (e.type === "summary") {
      setNotchProgress({ total: e.payload.total, done: e.payload.done + e.payload.skipped });
    }
  });
  let done = 0;
  let failed = 0;
  try {
    const result = await vynl.catalogueDownloadTracks(tracks, pl.id);
    done = result.done;
    failed = result.failed;
    try {
      await refreshAfterCatalogueSave();
    } catch (error) {
      console.warn("download refresh failed:", error);
    }
    if (failed === 0) {
      toasts.success(t("catalogue.downloadDone", { n: done, name: pl.name }));
    } else {
      toasts.error(t("catalogue.downloadPartial", { done, failed }));
    }
    return true;
  } catch (error) {
    console.warn("download failed:", error);
    toasts.error(t("catalogue.downloadPartial", { done, failed: tracks.length - done }));
    return false;
  } finally {
    off();
    clearNotchProgress();
  }
}

export async function movePlaylistTrack(opts: {
  pl: Playlist;
  fromPath: string;
  toPath: string;
}): Promise<void> {
  const { pl, fromPath, toPath } = opts;
  const from = pl.paths.findIndex((p) => normPath(p) === normPath(fromPath));
  const to = pl.paths.findIndex((p) => normPath(p) === normPath(toPath));
  if (from === to || from < 0 || to < 0) return;
  await moveInPlaylist(pl.id, from, to);
}

export async function removePlaylistTrack(opts: {
  pl: Playlist;
  target: LibraryTrack;
}): Promise<void> {
  await removeFromPlaylist(opts.pl.id, opts.target.path);
  toasts.success(t("playlist.removedTrack", { title: opts.target.title, name: opts.pl.name }));
}

export async function savePlaylistCoverFromFile(opts: { pl: Playlist; file: File }): Promise<void> {
  const { ext, data } = await normalizeCoverImage(opts.file);
  const savedPath = await vynl.savePlaylistCover(opts.pl.id, ext, data);
  await setPlaylistCover(opts.pl.id, savedPath);
}

export async function savePlaylistRenameAction(opts: {
  pl: Playlist;
  name: string;
}): Promise<boolean> {
  const next = opts.name.trim();
  if (!next || next === opts.pl.name) return true;
  await renamePlaylist(opts.pl.id, next);
  return true;
}

export async function removePlaylistCoverAction(pl: Playlist): Promise<void> {
  await setPlaylistCover(pl.id, null);
}

export async function confirmDeletePlaylistAction(pl: Playlist): Promise<void> {
  await deletePlaylist(pl.id);
  await selectPlaylist(null);
}
