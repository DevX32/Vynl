import type { CatalogueTrack } from "@lib/api/types";
import { readStringSet } from "@lib/util/storage";
import { vynl } from "@lib/api/vynl";
import { registerCatalogueTracks } from "./catalogue.svelte";

const CACHE_KEY = "vynl.taste.mix.v1";
const DISMISSED_KEY = "vynl.taste.dismissed.v1";

type MixCache = { profileKey: string; seedsKey: string; tracks: CatalogueTrack[] };

function readCache(): MixCache | null {
  if (typeof localStorage === "undefined") return null;
  try {
    const raw = localStorage.getItem(CACHE_KEY);
    if (!raw) return null;
    const v = JSON.parse(raw) as Partial<MixCache>;
    if (
      !v ||
      typeof v.profileKey !== "string" ||
      typeof v.seedsKey !== "string" ||
      !Array.isArray(v.tracks)
    )
      return null;
    return { profileKey: v.profileKey, seedsKey: v.seedsKey, tracks: v.tracks as CatalogueTrack[] };
  } catch {
    return null;
  }
}

function writeCache(value: MixCache): void {
  if (typeof localStorage === "undefined") return;
  try {
    localStorage.setItem(CACHE_KEY, JSON.stringify(value));
  } catch {}
}

function dismissed(): Set<string> {
  return readStringSet(DISMISSED_KEY);
}

function uniq(tracks: CatalogueTrack[]): CatalogueTrack[] {
  const seen = new Set<string>();
  const blocked = dismissed();
  const out: CatalogueTrack[] = [];
  for (const t of tracks) {
    if (!t?.id || seen.has(t.id) || blocked.has(t.id)) continue;
    seen.add(t.id);
    out.push(t);
  }
  return out;
}

const cached = readCache();
const initial = uniq(cached?.tracks ?? []);
let _tracks = $state<CatalogueTrack[]>(initial);
if (initial.length > 0) queueMicrotask(() => registerCatalogueTracks(initial));
let _seedsKey = $state(cached?.seedsKey ?? "");
let _profileKey = $state<string | null>(cached?.profileKey ?? null);
let _loading = $state(false);
let _error = $state<string | null>(null);
let _gen = 0;

export function getCatalogueTaste(): readonly CatalogueTrack[] {
  return _tracks;
}
export function getCatalogueTasteProfileKey(): string | null {
  return _profileKey;
}
export function isCatalogueTasteLoading(): boolean {
  return _loading;
}
export function getCatalogueTasteError(): string | null {
  return _error;
}

export function removeFromCatalogueTaste(id: string): void {
  if (!id) return;
  const next = _tracks.filter((t) => t.id !== id);
  if (next.length === _tracks.length) return;
  _tracks = next;
  if (_profileKey) writeCache({ profileKey: _profileKey, seedsKey: _seedsKey, tracks: _tracks });
}

export function resetCatalogueTaste(): void {
  _gen++;
  _tracks = [];
  _seedsKey = "";
  _profileKey = null;
  _loading = false;
  _error = null;
  if (typeof localStorage !== "undefined") {
    try {
      localStorage.removeItem(CACHE_KEY);
    } catch {}
  }
}

export async function loadCatalogueTaste(
  seeds: readonly string[],
  force = false,
  profileKey = "",
): Promise<void> {
  const key = seeds.join("|");
  if (!key) {
    resetCatalogueTaste();
    return;
  }
  if (!force && key === _seedsKey && (_tracks.length > 0 || _loading)) {
    if (profileKey && _profileKey !== profileKey) {
      _profileKey = profileKey;
      writeCache({ profileKey, seedsKey: _seedsKey, tracks: _tracks });
    }
    return;
  }

  const gen = ++_gen;
  _seedsKey = key;
  _loading = true;
  _error = null;
  try {
    const tracks = await vynl.catalogueTaste([...seeds]);
    if (gen !== _gen) return;
    _tracks = uniq(tracks);
    if (profileKey) _profileKey = profileKey;
    if (_profileKey) writeCache({ profileKey: _profileKey, seedsKey: _seedsKey, tracks: _tracks });
    registerCatalogueTracks(_tracks);
  } catch (e) {
    if (gen !== _gen) return;
    _error = e instanceof Error ? e.message : String(e);
    console.warn("catalogue taste failed:", e);
  } finally {
    if (gen === _gen) _loading = false;
  }
}
