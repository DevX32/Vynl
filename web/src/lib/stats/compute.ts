export interface TrackStat {
  title: string;
  artist: string;
  album: string;
  cover: string | null;
  plays: number;
  ms: number;
}

export interface YearStats {
  plays: number;
  ms: number;
  days: Record<string, number>;
  hours: number[];
  tracks: Record<string, TrackStat>;
}

export interface StatsBundle {
  years: Record<string, YearStats>;
}

export interface PlayInput {
  title: string;
  artist: string;
  album: string;
  cover: string | null;
  ms: number;
  at: number;
}

export interface ArtistStat {
  name: string;
  plays: number;
  seconds: number;
  cover: string | null;
}

export interface AlbumStat extends ArtistStat {
  cover: string | null;
}

export interface StatsSummary {
  year: number;
  plays: number;
  seconds: number;
  topArtists: ArtistStat[];
  topTracks: TrackStat[];
  topAlbums: AlbumStat[];
  hours: number[];
  peakHour: number;
  busiestDay: { date: string; plays: number } | null;
}

export const MAX_TRACKS_PER_YEAR = 300;
const MAX_DAYS = 370;

export function emptyYear(): YearStats {
  return { plays: 0, ms: 0, days: {}, hours: Array(24).fill(0), tracks: {} };
}

export function emptyBundle(): StatsBundle {
  return { years: {} };
}

export function statKey(title: string, artist: string): string {
  return `${title.trim().toLowerCase()}\u0000${artist.trim().toLowerCase()}`;
}

function pad(n: number): string {
  return String(n).padStart(2, "0");
}

function dayKey(at: number): string {
  const date = new Date(at);
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

function pruneTracks(tracks: Record<string, TrackStat>): void {
  const keys = Object.keys(tracks);
  if (keys.length <= MAX_TRACKS_PER_YEAR) return;
  keys
    .sort((a, b) => tracks[a].plays - tracks[b].plays || tracks[a].ms - tracks[b].ms)
    .slice(0, keys.length - MAX_TRACKS_PER_YEAR)
    .forEach((key) => delete tracks[key]);
}

function pruneDays(days: Record<string, number>): void {
  const keys = Object.keys(days);
  if (keys.length <= MAX_DAYS) return;
  keys
    .sort()
    .slice(0, keys.length - MAX_DAYS)
    .forEach((key) => delete days[key]);
}

export function addPlay(bundle: StatsBundle, play: PlayInput): StatsBundle {
  const date = new Date(play.at);
  const year = String(date.getFullYear());
  const current = bundle.years[year] ?? emptyYear();
  const ms = Math.max(0, Math.round(play.ms));
  const key = statKey(play.title, play.artist);
  const previous = current.tracks[key];

  const tracks = {
    ...current.tracks,
    [key]: previous
      ? {
          ...previous,
          album: play.album || previous.album,
          cover: play.cover ?? previous.cover,
          plays: previous.plays + 1,
          ms: previous.ms + ms,
        }
      : {
          title: play.title,
          artist: play.artist,
          album: play.album,
          cover: play.cover,
          plays: 1,
          ms,
        },
  };
  pruneTracks(tracks);

  const day = dayKey(play.at);
  const days = { ...current.days, [day]: (current.days[day] ?? 0) + 1 };
  pruneDays(days);

  const hours = current.hours.slice();
  hours[date.getHours()] += 1;

  return {
    years: {
      ...bundle.years,
      [year]: {
        plays: current.plays + 1,
        ms: current.ms + ms,
        days,
        hours,
        tracks,
      },
    },
  };
}

function nonNegative(value: unknown): number {
  return typeof value === "number" && Number.isFinite(value) && value >= 0 ? value : 0;
}

// shortcut: validates shape, not provenance, safe to upgrade if stats ever leave the device
export function normalizeBundle(value: unknown): StatsBundle {
  if (!value || typeof value !== "object") return emptyBundle();
  const years = (value as Record<string, unknown>).years;
  if (!years || typeof years !== "object") return emptyBundle();

  const out: Record<string, YearStats> = {};
  for (const [year, raw] of Object.entries(years)) {
    if (!raw || typeof raw !== "object") continue;
    const r = raw as Record<string, unknown>;

    const hours = Array.isArray(r.hours) ? r.hours : [];
    const cleanHours = Array.from({ length: 24 }, (_, i) => nonNegative(hours[i]));

    const days: Record<string, number> = {};
    if (r.days && typeof r.days === "object") {
      for (const [day, count] of Object.entries(r.days)) {
        if (/^\d{4}-\d{2}-\d{2}$/.test(day)) days[day] = nonNegative(count);
      }
    }

    const tracks: Record<string, TrackStat> = {};
    if (r.tracks && typeof r.tracks === "object") {
      for (const [key, rawTrack] of Object.entries(r.tracks)) {
        if (!rawTrack || typeof rawTrack !== "object") continue;
        const t = rawTrack as Record<string, unknown>;
        const title = typeof t.title === "string" ? t.title : "";
        const artist = typeof t.artist === "string" ? t.artist : "";
        if (!title && !artist) continue;
        tracks[key] = {
          title,
          artist,
          album: typeof t.album === "string" ? t.album : "",
          cover: typeof t.cover === "string" ? t.cover : null,
          plays: nonNegative(t.plays),
          ms: nonNegative(t.ms),
        };
      }
    }
    pruneTracks(tracks);
    pruneDays(days);

    const plays = nonNegative(r.plays);
    if (plays <= 0 && Object.keys(tracks).length === 0) continue;
    out[year] = { plays, ms: nonNegative(r.ms), days, hours: cleanHours, tracks };
  }
  return { years: out };
}

export function statsYears(bundle: StatsBundle): number[] {
  return Object.keys(bundle.years)
    .map(Number)
    .filter((year) => Number.isInteger(year) && (bundle.years[String(year)]?.plays ?? 0) > 0)
    .sort((a, b) => b - a);
}

// Recap window: December shows the current year, January catches up on the finished one.
export function recapYear(at = new Date()): number | null {
  const month = at.getMonth();
  if (month === 11) return at.getFullYear();
  if (month === 0) return at.getFullYear() - 1;
  return null;
}

export function summarizeYear(bundle: StatsBundle, year: number): StatsSummary | null {
  const stats = bundle.years[String(year)];
  if (!stats || stats.plays <= 0) return null;

  const tracks = Object.values(stats.tracks).sort((a, b) => b.plays - a.plays || b.ms - a.ms);

  const artists = new Map<string, ArtistStat>();
  for (const track of tracks) {
    const name = track.artist.trim();
    if (!name) continue;
    const entry = artists.get(name) ?? { name, plays: 0, seconds: 0, cover: track.cover };
    entry.plays += track.plays;
    entry.seconds += track.ms;
    entry.cover ??= track.cover;
    artists.set(name, entry);
  }

  const albums = new Map<string, AlbumStat>();
  for (const track of tracks) {
    const name = track.album.trim();
    if (!name) continue;
    const entry = albums.get(name) ?? {
      name,
      plays: 0,
      seconds: 0,
      cover: track.cover,
    };
    entry.plays += track.plays;
    entry.seconds += track.ms;
    entry.cover ??= track.cover;
    albums.set(name, entry);
  }

  let busiestDay: StatsSummary["busiestDay"] = null;
  for (const [date, plays] of Object.entries(stats.days)) {
    if (!busiestDay || plays > busiestDay.plays) busiestDay = { date, plays };
  }

  const peakHour = stats.hours.reduce((best, count, hour) => {
    return count > stats.hours[best] ? hour : best;
  }, 0);

  const round = (stat: ArtistStat): ArtistStat => ({
    ...stat,
    seconds: Math.round(stat.seconds / 1000),
  });

  return {
    year,
    plays: stats.plays,
    seconds: Math.round(stats.ms / 1000),
    topTracks: tracks.slice(0, 6),
    topArtists: [...artists.values()]
      .sort((a, b) => b.plays - a.plays)
      .slice(0, 6)
      .map(round),
    topAlbums: [...albums.values()]
      .sort((a, b) => b.plays - a.plays)
      .slice(0, 6)
      .map((album) => ({ ...round(album), cover: album.cover })),
    hours: stats.hours.slice(),
    peakHour,
    busiestDay,
  };
}
