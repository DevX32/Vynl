import type { NowPlaying } from "@lib/api/types";
import { vynl } from "@lib/api/vynl";
import {
  addPlay,
  emptyBundle,
  normalizeBundle,
  recapYear,
  statsYears,
  summarizeYear,
  type StatsBundle,
  type StatsSummary,
} from "@lib/stats/compute";

const STORAGE_KEY = "vynl.stats.v1";
const RECAP_SEEN_KEY = "vynl.stats.recapSeen.v1";

function loadBundle(): StatsBundle {
  if (typeof localStorage === "undefined") return emptyBundle();
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    return raw ? normalizeBundle(JSON.parse(raw)) : emptyBundle();
  } catch (error) {
    console.warn("stats load failed:", error);
    return emptyBundle();
  }
}

let _bundle = $state<StatsBundle>(loadBundle());

let saveTimer: ReturnType<typeof setTimeout> | null = null;

function persistNow(): void {
  if (typeof localStorage === "undefined") return;
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(_bundle));
  } catch (error) {
    console.warn("stats save failed:", error);
  }
  void vynl.statsSave(_bundle).catch(() => {});
}

function persist(): void {
  if (typeof localStorage === "undefined") return;
  if (saveTimer) clearTimeout(saveTimer);
  saveTimer = setTimeout(() => {
    saveTimer = null;
    persistNow();
  }, 1500);
}

if (typeof window !== "undefined") {
  const flush = () => {
    if (!saveTimer) return;
    clearTimeout(saveTimer);
    saveTimer = null;
    persistNow();
  };
  window.addEventListener("pagehide", flush);
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "hidden") flush();
  });
}

export function recordStatPlay(track: NowPlaying, at = Date.now(), listenedMs?: number): void {
  const seconds = Number.isFinite(track.duration) && track.duration > 0 ? track.duration : 0;
  const ms = listenedMs && listenedMs > 0 ? Math.round(listenedMs) : seconds * 1000;
  _bundle = addPlay(_bundle, {
    title: track.title,
    artist: track.artist,
    album: track.album,
    cover: track.cover,
    ms,
    at,
  });
  persist();
}

export function getStatsSummary(year = new Date().getFullYear()): StatsSummary | null {
  return summarizeYear(_bundle, year);
}

export function getStatsYears(): number[] {
  return statsYears(_bundle);
}

function recapSeen(): number {
  if (typeof localStorage === "undefined") return 0;
  try {
    return Number(localStorage.getItem(RECAP_SEEN_KEY)) || 0;
  } catch {
    return 0;
  }
}

export function getPendingRecap(): StatsSummary | null {
  const year = recapYear();
  if (year === null || recapSeen() >= year) return null;
  return summarizeYear(_bundle, year);
}

export function markRecapSeen(year: number): void {
  if (typeof localStorage === "undefined") return;
  try {
    localStorage.setItem(RECAP_SEEN_KEY, String(year));
  } catch (error) {
    console.warn("stats recap flag failed:", error);
  }
}
