import {
  getCurrentTrack,
  getCurrentTime,
  patchNowPlaying,
  setNowPlaying,
  updatePlaying,
  updateTime,
  clearUserQueue,
  removeFromUserQueue,
  advanceContextIndex,
  getUserQueuePaths,
  setContextQueue,
  recordShuffleTrack,
  nowPlayingFromTrack,
  findTrackById,
  hasPath,
  pathIndex,
  consumePendingRestoreSeek,
} from "@state/now-playing.svelte";
import {
  getCurrentVolume,
  getCurrentMuted,
  getCurrentShuffle,
  getPlaybackSpeed,
  getReplayGain,
  setPlayError,
  setVolume,
} from "@state/player.svelte";
import { vynl } from "@lib/api/vynl";
import { clamp01 } from "@lib/ui/pointer";
import { catalogueIdFromPath as catalogueIdOf, cataloguePath } from "@lib/api/catalogue";
import { t } from "@lib/i18n";
import type { CatalogueStreamInfo, SearchResult } from "@lib/api/types";
import {
  isJamConnected,
  isJamGuestControl,
  isJamHost,
  jamGuestRequest,
} from "@state/listen-together.svelte";
import { isSeekUnsupported, extractVideoId, shareableCover } from "./utils";
import { cancelSeek } from "./seek";
import { updateMediaSession } from "./media";
import { prebufferState, schedulePrebuffers } from "./prebuffer";
import {
  playbackPhase,
  beginPlayReconcile,
  finishPlayReconcile,
  reconcileIsStale,
  resetCrossfade,
} from "./reconcile";
import { retryState, clearRetry, handlePlayReject } from "./retry";
import { ps, nextPlayGeneration } from "./state";

function jamGuestLocked(): boolean {
  return isJamConnected() && !isJamHost();
}

function jamGuestControlled(): boolean {
  return jamGuestLocked() && isJamGuestControl();
}
export function applyVolume(): void {
  const raw = getCurrentMuted() ? 0 : getCurrentVolume();
  void vynl.playerSetVolume(Math.round(raw * 100)).catch(() => {});
}

export function applySpeed(): void {
  void vynl.playerSetSpeed(getPlaybackSpeed()).catch(() => {});
}

export function applyReplayGain(): void {
  void vynl.playerSetReplayGain(getReplayGain()).catch(() => {});
}

export function setVolumeAt(ratio: number): void {
  setVolume(clamp01(ratio));
  applyVolume();
}

async function resolveMissingLocalFallback(_path: string): Promise<SearchResult | null> {
  const np = getCurrentTrack();
  if (!np) return null;
  const query = [np.artist, np.title].filter(Boolean).join(" ").trim();
  if (!query) return null;
  try {
    const results = await vynl.searchTracks(query, 5);
    return results[0] ?? null;
  } catch (e) {
    console.warn("[player] missing track search failed", e);
  }
  return null;
}

async function playNative(
  path: string,
  seekTo: number | undefined,
  generation: number,
): Promise<CatalogueStreamInfo | null> {
  if (seekTo !== undefined && (!Number.isFinite(seekTo) || seekTo < 0)) {
    throw new Error("invalid seek time");
  }
  const normalizedSeek = seekTo !== undefined && seekTo > 0 ? seekTo : undefined;
  const videoId = catalogueIdOf(path);
  if (videoId) {
    const np = getCurrentTrack();
    void vynl.playerFadeTo(generation, 0, 0.12).catch(() => {});
    try {
      const info = await vynl.catalogueStream(videoId, normalizedSeek, np?.duration, generation);
      if (normalizedSeek === undefined) prebufferState.delete(videoId);
      return info;
    } catch (e) {
      void vynl.playerFadeTo(generation, 1, 0.08).catch(() => {});
      throw e;
    }
  }
  try {
    await vynl.playerPlay(path, normalizedSeek, generation);
  } catch (error) {
    if (generation !== ps.playGeneration) throw error;
    const missing = await resolveMissingLocalFallback(path);
    if (missing?.id) {
      const np = getCurrentTrack();
      const info = await vynl.catalogueStream(missing.id, normalizedSeek, np?.duration, generation);
      if (normalizedSeek === undefined) prebufferState.delete(missing.id);
      if (generation === ps.playGeneration) {
        patchNowPlaying({
          id: missing.id,
          path: cataloguePath(missing.id),
          title: missing.title,
          artist: missing.artist,
          album: missing.album ?? np?.album ?? "",
          cover: missing.cover ?? undefined,
          duration:
            info?.duration && info.duration > 0
              ? info.duration
              : (missing.duration ?? np?.duration ?? 0),
          sourceUrl: np?.sourceUrl,
        });
      }
      return info;
    }
    if (normalizedSeek === undefined || !isSeekUnsupported(error)) {
      throw error;
    }
    await vynl.playerPlay(path, undefined, generation);
    if (generation === ps.playGeneration) updateTime(0);
  }
  return null;
}

export function loadAndPlayNative(path: string, gen: number, seekTo?: number): void {
  beginPlayReconcile(gen);
  schedulePrebuffers();
  void playNative(path, seekTo, gen)
    .then((info) => {
      finishPlayReconcile(gen);
      if (gen !== ps.playGeneration) return;
      if (info?.duration && info.duration > 0) {
        const np = getCurrentTrack();
        if (np && !(np.duration > 0)) {
          patchNowPlaying({ duration: info.duration });
        }
      }
      if (playbackPhase.pendingStreamError) return;
      updatePlaying(true);
      updateMediaSession();
      schedulePrebuffers();
    })
    .catch((err) => {
      finishPlayReconcile(gen);
      if (gen !== ps.playGeneration) return;
      handlePlayReject(err);
    });
}

export function retryCurrentTrack(failedId: string | null): void {
  const np = getCurrentTrack();
  if (!np?.path) return;
  if (failedId !== null && np.id !== failedId) return;
  clearRetry();
  setPlayError(null);
  playbackPhase.pendingStreamError = null;
  resetCrossfade();
  cancelSeek(false);
  const gen = nextPlayGeneration(playbackPhase.crossfadePending);
  const seekTo = getCurrentTime() > 0 ? getCurrentTime() : undefined;
  setNowPlaying({ ...np, playing: true });
  loadAndPlayNative(np.path, gen, seekTo);
}

export function playTrack(
  id: string,
  contextPaths?: string[],
  seekTo?: number,
  sync = false,
): void {
  if (!sync && jamGuestLocked()) {
    if (jamGuestControlled()) {
      const track = findTrackById(id);
      if (!track) return;
      const vid = catalogueIdOf(track.path) ?? extractVideoId(track.sourceUrl ?? "");
      if (vid) {
        jamGuestRequest({
          k: "play",
          track: {
            id: vid,
            title: track.title,
            artist: track.artist,
            duration: track.duration > 0 ? track.duration : null,
            cover: shareableCover(vid, track.cover),
          },
        });
      }
    }
    return;
  }
  const track = findTrackById(id);
  if (!track) {
    setPlayError(t("error.couldNotPlay"));
    return;
  }
  clearRetry();

  if (contextPaths && contextPaths.length > 0) {
    clearUserQueue();
    const startIdx = pathIndex(contextPaths, track.path);
    setContextQueue(contextPaths, startIdx >= 0 ? startIdx : 0, track.path);
  } else {
    if (hasPath(getUserQueuePaths(), track.path)) {
      removeFromUserQueue(track.path);
    }
    advanceContextIndex(track.id);
    if (getCurrentShuffle()) recordShuffleTrack(track.path);
  }

  setPlayError(null);
  playbackPhase.pendingStreamError = null;
  resetCrossfade();
  retryState.failures = 0;
  cancelSeek(false);
  const gen = nextPlayGeneration(playbackPhase.crossfadePending);
  const startAt = seekTo ?? consumePendingRestoreSeek(track.id);
  setNowPlaying({ ...nowPlayingFromTrack(track, startAt ?? 0), playing: true });
  loadAndPlayNative(track.path, gen, startAt);
}

async function resumeOrPlay(
  path: string,
  seekTo?: number,
  generation = ps.playGeneration,
): Promise<void> {
  if (generation === ps.playGeneration) {
    clearRetry();
    playbackPhase.pendingStreamError = null;
  }
  const token = ps.resumeToken;
  beginPlayReconcile(generation);
  try {
    let resumed = false;
    try {
      resumed = await vynl.playerResume(generation);
    } catch (e) {
      console.warn("[vynl] playerResume failed, falling back to play:", e);
    }
    if (generation !== ps.playGeneration || token !== ps.resumeToken) return;
    if (!resumed) {
      const duration = getCurrentTrack()?.duration ?? 0;
      const atEnd = duration > 0 && seekTo !== undefined && seekTo >= Math.max(0, duration - 0.5);
      await playNative(path, atEnd ? undefined : seekTo, generation);
    }
    if (generation !== ps.playGeneration || token !== ps.resumeToken) return;
    updatePlaying(true);
    updateMediaSession();
  } finally {
    finishPlayReconcile(generation);
  }
}

export function pausePlayback(sync = false): void {
  if (!sync && jamGuestLocked()) return;
  const generation = ps.playGeneration;
  ps.resumeToken += 1;
  const token = ps.resumeToken;
  ps.pauseIntent += 1;
  const finish = (): void => {
    ps.pauseIntent -= 1;
    if (generation !== ps.playGeneration) return;
    if (token !== ps.resumeToken) return;
    updatePlaying(false);
    updateMediaSession();
  };
  void vynl
    .playerPause(generation)
    .then(finish)
    .catch((error) => {
      console.warn("[vynl] pause failed:", error);
      finish();
    });
}

export function toggle(sync = false): void {
  if (!sync && jamGuestLocked()) return;
  if (reconcileIsStale()) {
    playbackPhase.pendingPlayGeneration = null;
    playbackPhase.playReconcileStartedAt = 0;
  }
  const np = getCurrentTrack();
  if (!np) return;
  const pausePending = ps.pauseIntent > 0;
  const effectivelyPlaying = (np.playing && !pausePending) || ps.resumePending > 0;
  if (effectivelyPlaying) {
    if (pausePending || ps.resumePending > 0) return;
    pausePlayback(sync);
  } else {
    if (pausePending) return;
    const seekTo = getCurrentTime() || 0;
    if (np.path) {
      ps.resumeToken += 1;
      ps.resumePending += 1;
      const resumeGeneration = ps.playGeneration;
      void resumeOrPlay(np.path, seekTo > 0 ? seekTo : undefined, resumeGeneration)
        .catch((error) => {
          if (resumeGeneration !== ps.playGeneration) return;
          handlePlayReject(error);
        })
        .finally(() => {
          ps.resumePending -= 1;
        });
    }
  }
}
