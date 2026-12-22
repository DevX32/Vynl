import type { ImportProgressEvent } from "@lib/api/types";
import { t } from "@lib/i18n";

export type Phase = "link" | "destination" | "importing";
export type DestTab = "new" | "existing";
export type StageKey = "resolve" | "match" | "save";
export type StageStatus = "pending" | "active" | "done";

export interface StageView {
  key: StageKey;
  label: string;
  status: StageStatus;
  done: number;
  total: number;
  detail: string;
}

export function looksValid(raw: string): boolean {
  const v = raw.trim().toLowerCase();
  if (
    v.includes("open.spotify.com") ||
    v.includes("spotify:") ||
    v.includes("spotify.link") ||
    v.includes("spotify.app.link")
  ) {
    return true;
  }
  return /youtube\.com\/|youtu\.be\/|music\.youtube\.com\//.test(v);
}

export const norm = (s: string): string => s.trim().toLowerCase();

export const trackLabel = (n: number): string =>
  n === 1 ? t("common.trackLc") : t("common.tracks");

export function buildStageViews(opts: {
  phase: Phase;
  resolving: boolean;
  tracks: number;
  resolved: boolean;
  resolveState: ImportProgressEvent | null;
  matchState: ImportProgressEvent | null;
  saveState: ImportProgressEvent | null;
}): StageView[] {
  const { phase, resolving, tracks, resolved, resolveState, matchState, saveState } = opts;
  const matchDone =
    matchState !== null && matchState.total > 0 && matchState.done >= matchState.total;
  const saveDone = saveState !== null && saveState.total > 0 && saveState.done >= saveState.total;

  const resolveStatus: StageStatus = resolved
    ? "done"
    : resolveState || resolving
      ? "active"
      : "pending";
  const resolveDetail = resolved
    ? `${tracks} ${trackLabel(tracks)}`
    : resolveState
      ? resolveState.total > 0
        ? `${resolveState.done} / ${resolveState.total}`
        : `${resolveState.done} ${t("common.tracks")}`
      : resolving
        ? "…"
        : "";

  const matchStatus: StageStatus =
    phase === "importing" ? (matchDone ? "done" : "active") : matchDone ? "done" : "pending";
  const matchDetail =
    matchState && matchState.total > 0
      ? `${matchState.done} / ${matchState.total}`
      : matchDone && tracks > 0
        ? `${tracks} / ${tracks}`
        : "";

  const saveStatus: StageStatus = saveDone
    ? "done"
    : saveState || (phase === "importing" && matchDone)
      ? "active"
      : "pending";
  const saveDetail = saveState ? `${saveState.done} / ${saveState.total}` : "";

  return [
    {
      key: "resolve",
      label: t("moveToVynl.stageResolve"),
      status: resolveStatus,
      done: resolveState?.done ?? 0,
      total: resolveState?.total ?? 0,
      detail: resolveDetail,
    },
    {
      key: "match",
      label: t("moveToVynl.stageMatch"),
      status: matchStatus,
      done: matchState?.done ?? 0,
      total: matchState?.total ?? tracks,
      detail: matchDetail,
    },
    {
      key: "save",
      label: t("moveToVynl.stageSave"),
      status: saveStatus,
      done: saveState?.done ?? 0,
      total: saveState?.total ?? 3,
      detail: saveDetail,
    },
  ];
}
