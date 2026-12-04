import { invoke, type InvokeArgs } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { openUrl } from "@tauri-apps/plugin-opener";
import { relaunch } from "@tauri-apps/plugin-process";
import type {
  Collection,
  DownloadEvent,
  DownloadOpts,
  DownloadSummary,
  ExportSummary,
  LibraryTrack,
  RestoredBackup,
  LyricsLookup,
  LyricsResult,
  NowPlayingState,
  PlaybackTick,
  Playlist,
  PlaylistMeta,
  RpcPresence,
  SearchCandidate,
  Settings,
  SearchResult,
  ToolName,
  ToolStatus,
  TrackTags,
  MobileSyncStatus,
  SyncStatus,
  SyncAuthResult,
  UpdateStatus,
  EqDesign,
  MediaUpdate,
  MediaControlEvent,
  StreamErrorEvent,
  TasteEntry,
  CatalogueAddResult,
  CatalogueAlbumDetail,
  CatalogueArtist,
  CataloguePlaylistDetail,
  CataloguePlaylistPage,
  CatalogueSearchResults,
  CatalogueStreamInfo,
  CatalogueTrack,
  DeleteTracksResult,
  StreamImportResult,
  ImportProgressEvent,
} from "../lib/types";

async function cmd<T>(command: string, args?: InvokeArgs): Promise<T> {
  return invoke<T>(command, args);
}

let appUpdateCheck: Promise<UpdateStatus> | null = null;
let appUpdateInstall: Promise<void> | null = null;

const APP_UPDATE_CACHE_MS = 5 * 60 * 1000;
let appUpdateCache: { status: UpdateStatus; at: number } | null = null;

function rememberUpdateStatus(status: UpdateStatus): void {
  appUpdateCache = { status, at: Date.now() };
}

function checkAppUpdate(force = false): Promise<UpdateStatus> {
  if (
    !force &&
    appUpdateCache &&
    Date.now() - appUpdateCache.at < APP_UPDATE_CACHE_MS
  ) {
    return Promise.resolve(appUpdateCache.status);
  }
  if (!appUpdateCheck) {
    appUpdateCheck = cmd<UpdateStatus>("check_app_update")
      .then((status) => {
        rememberUpdateStatus(status);
        return status;
      })
      .finally(() => {
        appUpdateCheck = null;
      });
  }
  return appUpdateCheck;
}

function installAppUpdate(): Promise<void> {
  if (!appUpdateInstall) {
    appUpdateInstall = cmd<void>("install_app_update").finally(() => {
      appUpdateInstall = null;
    });
  }
  return appUpdateInstall;
}

export const vynl = {
  resolve: (url: string): Promise<Collection> => cmd("resolve", { url }),

  searchTracks: (
    query: string,
    limit?: number,
    offset?: number,
  ): Promise<SearchResult[]> =>
    cmd("search_tracks", { query, limit: limit ?? 20, offset: offset ?? 0 }),

  downloadedPaths: (collection: Collection): Promise<string[]> =>
    cmd("downloaded_paths", { collection }),
  checkDuplicates: (collection: Collection): Promise<Record<string, string>> =>
    cmd("check_duplicates", { collection }),
  startDownload: (collection: Collection, opts?: DownloadOpts): Promise<void> =>
    cmd("start_download", { collection, opts: opts ?? null }),

  cancelDownload: (): Promise<void> => cmd("cancel_download"),

  exportBackup: (): Promise<ExportSummary | null> => cmd("export_backup", {}),

  importBackup: (): Promise<RestoredBackup | null> => cmd("import_backup"),

  matches: (
    collection: Collection,
  ): Promise<Record<string, SearchCandidate[]>> =>
    cmd("matches", { collection }),

  syncDone: (collection: Collection): Promise<string[]> =>
    cmd("sync_done", { collection }),

  getSettings: (): Promise<Settings> => cmd("get_settings"),

  getEqDesign: (): Promise<EqDesign> => cmd("get_eq_design"),

  setSettings: (patch: Partial<Settings>): Promise<Settings> =>
    cmd("set_settings", { patch }),

  pickOutputFolder: (): Promise<string | null> => cmd("pick_output_folder"),

  getMobileSyncStatus: (): Promise<MobileSyncStatus> =>
    cmd("get_mobile_sync_status"),

  setMobileSyncEnabled: (enabled: boolean): Promise<MobileSyncStatus> =>
    cmd("set_mobile_sync_enabled", { enabled }),

  rotateMobileSyncPin: (): Promise<MobileSyncStatus> =>
    cmd("rotate_mobile_sync_pin"),

  getTools: (): Promise<ToolStatus[]> => cmd("get_tools"),

  checkToolUpdates: (): Promise<ToolStatus[]> => cmd("check_tool_updates"),

  installTool: (name: ToolName): Promise<void> => cmd("install_tool", { name }),

  getLibrary: (): Promise<LibraryTrack[]> => cmd("get_library"),

  deleteLibraryTrack: (path: string, id?: string): Promise<void> =>
    cmd("delete_library_track", { path, id }),

  deleteAllLibraryTracks: (): Promise<DeleteTracksResult> =>
    cmd("delete_all_library_tracks"),

  mediaUpdate: (state: MediaUpdate | null): Promise<void> =>
    cmd("media_update", { state }),

  mediaControlsReady: (): Promise<void> => cmd("media_controls_ready"),

  onMediaControl: (
    cb: (event: MediaControlEvent) => void,
    onReady?: () => void,
  ): (() => void) =>
    onEvent<MediaControlEvent>("vynl:media-control", cb, onReady),

  listPlaylists: (): Promise<PlaylistMeta[]> => cmd("list_playlists"),

  getPlaylist: (id: string): Promise<Playlist | null> =>
    cmd("get_playlist", { id }),

  createPlaylist: (name: string): Promise<Playlist> =>
    cmd("create_playlist", { name }),

  reorderPlaylists: (ids: string[]): Promise<void> =>
    cmd("reorder_playlists", { ids }),

  renamePlaylist: (id: string, name: string): Promise<Playlist> =>
    cmd("rename_playlist", { id, name }),

  deletePlaylist: (id: string): Promise<DeleteTracksResult> =>
    cmd("delete_playlist", { id }),

  addToPlaylist: (id: string, paths: string[]): Promise<Playlist> =>
    cmd("add_to_playlist", { id, paths }),

  removeFromPlaylist: (id: string, trackPath: string): Promise<Playlist> =>
    cmd("remove_from_playlist", { id, trackPath }),

  moveInPlaylist: (id: string, from: number, to: number): Promise<Playlist> =>
    cmd("move_in_playlist", { id, from, to }),

  setPlaylistCover: (id: string, cover: string | null): Promise<Playlist> =>
    cmd("set_playlist_cover", { id, cover }),

  savePlaylistCover: (
    id: string,
    ext: string,
    data: number[],
  ): Promise<string> => cmd("save_playlist_cover", { id, ext, data }),

  syncStatus: (): Promise<SyncStatus> => cmd("sync_status"),

  syncSignIn: (email: string, password: string): Promise<SyncAuthResult> =>
    cmd("sync_sign_in", { email, password }),

  syncSignUp: (email: string, password: string): Promise<SyncAuthResult> =>
    cmd("sync_sign_up", { email, password }),

  syncConfirmEmail: (tokenHash: string, emailType: string): Promise<boolean> =>
    cmd("sync_confirm_email", { tokenHash, emailType }),

  takePendingConfirmUrl: (): Promise<string | null> =>
    cmd("take_pending_confirm_url"),

  syncSignOut: (): Promise<void> => cmd("sync_sign_out"),

  listenAlongStart: (payload: Record<string, unknown>): Promise<string> => cmd("listen_along_start", { payload }),
  listenAlongUpdate: (code: string, payload: Record<string, unknown>): Promise<void> => cmd("listen_along_update", { code, payload }),
  listenAlongStop: (code: string): Promise<void> => cmd("listen_along_stop", { code }),
  listenAlongGet: (code: string): Promise<Record<string, unknown> | null> => cmd("listen_along_get", { code }),

  syncPull: (): Promise<unknown> => cmd("sync_pull", {}),

  syncPush: (): Promise<void> => cmd("sync_push", {}),

  syncNow: (): Promise<unknown> => cmd("sync_now", {}),

  markSyncDirty: (parts?: { settings?: boolean; playlists?: boolean; taste?: boolean }): Promise<void> =>
    cmd("sync_mark_dirty", parts ?? {}),

  syncResolveMissingSource: (path: string): Promise<string | null> =>
    cmd("sync_resolve_missing_source", { path }),

  lyricsLocal: (file: string): Promise<LyricsResult | null> =>
    cmd("lyrics_local", { file }),

  lyricsFetch: (
    lookup: LyricsLookup,
    force = false,
  ): Promise<LyricsResult | null> => cmd("lyrics_fetch", { lookup, force }),

  lyricsEmbed: (payload: { file: string; text: string }): Promise<void> =>
    cmd("lyrics_embed", payload),

  lyricsSave: (payload: {
    file: string;
    kind: LyricsResult["kind"];
    text: string;
  }): Promise<void> => cmd("lyrics_save", payload),

  lyricsSearch: (opts: {
    query: string;
    trackName?: string;
    artistName?: string;
  }): Promise<import("../lib/types").LrcSearchResult[]> =>
    cmd("lyrics_search", opts),

  lyricsTranslate: (lines: string[], targetLang: string): Promise<(string | null)[]> =>
    cmd("lyrics_translate", { lines, targetLang }),

  rpcUpdate: (state: RpcPresence | null): Promise<void> =>
    cmd("rpc_update", { state }),

  copyText: (text: string): Promise<void> => writeText(text),

  openExternal: (url: string): Promise<void> => openUrl(url),

  onToolsUpdate: (cb: (status: ToolStatus) => void): (() => void) =>
    onEvent<ToolStatus>("vynl:tools:update", cb),

  onDownloadEvent: (cb: (e: DownloadEvent) => void): (() => void) =>
    onEvent<DownloadEvent>("vynl:dl", cb),

  saveNowPlaying: (state: NowPlayingState): Promise<void> =>
    cmd("save_now_playing", { state }),

  loadNowPlaying: (): Promise<NowPlayingState | null> =>
    cmd("load_now_playing"),

  clearNowPlaying: (): Promise<void> => cmd("clear_now_playing"),

  checkAppUpdate,

  installAppUpdate,

  restartApp: (): Promise<void> => relaunch(),

  onUpdateStatus: (cb: (status: UpdateStatus) => void): (() => void) =>
    onEvent<UpdateStatus>("vynl:update:status", (status) => {
      rememberUpdateStatus(status);
      cb(status);
    }),

  onToast: (cb: (summary: DownloadSummary) => void): (() => void) =>
    onEvent<DownloadSummary>("vynl:toast", cb),

  onLibraryUpdated: (
    cb: (tracks: LibraryTrack[]) => void,
    onReady?: () => void,
  ): (() => void) => onEvent<LibraryTrack[]>("library-updated", cb, onReady),

  playerPlay: (
    path: string,
    seekTo?: number,
    generation?: number,
  ): Promise<void> =>
    cmd("player_play", {
      path,
      seekTo: seekTo ?? null,
      generation: generation ?? 0,
    }),

  playerStop: (generation?: number): Promise<void> =>
    cmd("player_stop", { generation: generation ?? 0 }),

  playerPause: (generation?: number): Promise<void> =>
    cmd("player_pause", { generation: generation ?? 0 }),

  playerResume: (generation?: number): Promise<boolean> =>
    cmd("player_resume", { generation: generation ?? 0 }),

  playerCrossfade: (
    path: string,
    generation: number,
    fadeSecs: number,
  ): Promise<void> => cmd("player_crossfade", { path, generation, fadeSecs }),

  playerSeek: (time: number, generation?: number): Promise<void> =>
    cmd("player_seek", { time, generation: generation ?? 0 }),

  playerSetVolume: (vol: number): Promise<void> =>
    cmd("player_set_volume", { vol }),

  playerSetSpeed: (speed: number): Promise<void> =>
    cmd("player_set_speed", { speed }),

  playerSetReplayGain: (enabled: boolean): Promise<void> =>
    cmd("player_set_replay_gain", { enabled }),

  playerGetPosition: (generation?: number): Promise<number> =>
    cmd("player_get_position", { generation: generation ?? 0 }),

  playerIsPlaying: (generation?: number): Promise<boolean> =>
    cmd("player_is_playing", { generation: generation ?? 0 }),

  onPlaybackTick: (cb: (tick: PlaybackTick) => void): (() => void) =>
    onEvent<PlaybackTick>("vynl:player:tick", cb),

  onStreamError: (cb: (event: StreamErrorEvent) => void): (() => void) =>
    onEvent<StreamErrorEvent>("vynl:player:stream-error", cb),

  libraryReadTags: (file: string): Promise<TrackTags> =>
    cmd("library_read_tags", { file }),

  libraryWriteTags: (file: string, tags: TrackTags): Promise<void> =>
    cmd("library_write_tags", { file, tags }),

  tasteLoad: (): Promise<TasteEntry[]> => cmd("taste_load"),

  tasteSave: (entries: TasteEntry[]): Promise<void> =>
    cmd("taste_save", { entries }),

  cacheRemoteAudio: (url: string, key: string): Promise<string> =>
    cmd("cache_remote_audio", { url, key }),

  clearStorageCache: (): Promise<number> => cmd("clear_storage_cache"),

  downloadsStats: (): Promise<{ files: number; bytes: number }> =>
    cmd("downloads_stats"),

  catalogueSearch: (query: string): Promise<CatalogueSearchResults> =>
    cmd("catalogue_search", { query }),

  catalogueTaste: (seeds: string[]): Promise<CatalogueTrack[]> =>
    cmd("catalogue_taste", { seeds }),

  cacheCover: (url: string): Promise<string> => cmd("catalogue_cover", { url }),

  catalogueAlbum: (id: string): Promise<CatalogueAlbumDetail> =>
    cmd("catalogue_album", { id }),

  catalogueArtist: (id: string): Promise<CatalogueArtist> =>
    cmd("catalogue_artist", { id }),

  cataloguePlaylist: (id: string): Promise<CataloguePlaylistDetail> =>
    cmd("catalogue_playlist", { id }),

  cataloguePlaylistPage: (token: string): Promise<CataloguePlaylistPage> =>
    cmd("catalogue_playlist_page", { token }),

  cataloguePrebuffer: (
    videoId: string,
    duration?: number | null,
  ): Promise<CatalogueStreamInfo> =>
    cmd("catalogue_prebuffer", { videoId, duration: duration ?? null }),

  catalogueDiscardPrebuffer: (videoId: string): Promise<void> =>
    cmd("catalogue_discard_prebuffer", { videoId }),

  catalogueStream: (
    videoId: string,
    start: number | undefined,
    duration: number | null | undefined,
    generation: number,
  ): Promise<CatalogueStreamInfo> =>
    cmd("catalogue_stream", {
      videoId,
      start: start ?? null,
      duration: duration ?? null,
      generation,
    }),

  catalogueCrossfadeStream: (
    videoId: string,
    duration: number | null | undefined,
    generation: number,
    fadeSecs: number,
  ): Promise<void> =>
    cmd("catalogue_crossfade_stream", {
      videoId,
      duration: duration ?? null,
      generation,
      fadeSecs,
    }),

  catalogueSeekStream: (
    videoId: string,
    time: number,
    duration: number | null | undefined,
    generation: number,
    playing: boolean,
    requestId: number,
  ): Promise<void> =>
    cmd("catalogue_seek_stream", {
      videoId,
      time,
      duration: duration ?? null,
      generation,
      playing,
      requestId,
    }),

  catalogueAddToPlaylist: (
    track: CatalogueTrack,
    playlistId?: string | null,
    playlistName?: string | null,
  ): Promise<CatalogueAddResult> =>
    cmd("catalogue_add_to_playlist", {
      track,
      playlistId: playlistId ?? null,
      playlistName: playlistName ?? null,
    }),

  catalogueSaveToPlaylist: (
    track: CatalogueTrack,
    playlistId?: string | null,
    playlistName?: string | null,
  ): Promise<Playlist> =>
    cmd("catalogue_save_to_playlist", {
      track,
      playlistId: playlistId ?? null,
      playlistName: playlistName ?? null,
    }),

  importStreamPlaylist: (
    collection: Collection,
    playlistId?: string | null,
    playlistName?: string | null,
  ): Promise<StreamImportResult> =>
    cmd("import_stream_playlist", {
      collection,
      playlistId: playlistId ?? null,
      playlistName: playlistName ?? null,
    }),

  cancelStreamImport: (): Promise<void> => cmd("cancel_stream_import"),

  onImportProgress: (cb: (event: ImportProgressEvent) => void): (() => void) =>
    onEvent<ImportProgressEvent>("vynl:import:progress", cb),

  clearAudioCache: (): Promise<void> => cmd("clear_audio_cache"),
};

function onEvent<T>(
  event: string,
  cb: (payload: T) => void,
  onReady?: () => void,
): () => void {
  let unlisten: UnlistenFn | null = null;
  let disposed = false;
  let unlistenCalled = false;
  const p = listen<T>(event, (e) => cb(e.payload));
  p.then(
    (fn) => {
      onReady?.();
      if (disposed) {
        if (!unlistenCalled) {
          unlistenCalled = true;
          fn();
        }
        return;
      }
      unlisten = fn;
    },
    () => onReady?.(),
  );
  return () => {
    if (disposed) return;
    disposed = true;
    if (unlisten) {
      unlistenCalled = true;
      unlisten();
    } else if (!unlistenCalled) {
      unlistenCalled = true;
      void p.then(
        (fn) => fn(),
        () => {},
      );
    }
  };
}
