import type { NowPlaying } from "@lib/api/types";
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

function persist(): void {
  if (typeof localStorage === "undefined") return;
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(_bundle));
  } catch (error) {
    console.warn("stats save failed:", error);
  }
}

export function recordStatPlay(track: NowPlaying): void {
  const seconds = Number.isFinite(track.duration) && track.duration > 0 ? track.duration : 0;
  _bundle = addPlay(_bundle, {
    title: track.title,
    artist: track.artist,
    album: track.album,
    cover: track.cover,
    ms: seconds * 1000,
    at: Date.now(),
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

// Pops the finished year's recap once, on the first launch in December or January.
// shortcut: checked at launch only, an app left open across New Year waits for the next launch
export function takeYearEndRecap(): StatsSummary | null {
  const year = recapYear();
  if (year === null || recapSeen() >= year) return null;
  const summary = summarizeYear(_bundle, year);
  if (!summary) return null;
  try {
    localStorage.setItem(RECAP_SEEN_KEY, String(year));
  } catch (error) {
    console.warn("stats recap flag failed:", error);
  }
  return summary;
}
