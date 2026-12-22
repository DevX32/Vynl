import type { StatsSummary } from "@lib/stats/compute";

export type CardStyle = "sleeve" | "ticket" | "type" | "cover" | "index";
export const CARD_W = 1080;
export const CARD_H = 1350;
export const cardStyles: { id: CardStyle; labelKey: string; noteKey: string }[] = [
  { id: "sleeve", labelKey: "stats.styleSleeve", noteKey: "stats.styleSleeveNote" },
  { id: "ticket", labelKey: "stats.styleTicket", noteKey: "stats.styleTicketNote" },
  { id: "type", labelKey: "stats.styleType", noteKey: "stats.styleTypeNote" },
  { id: "cover", labelKey: "stats.styleCover", noteKey: "stats.styleCoverNote" },
  { id: "index", labelKey: "stats.styleIndex", noteKey: "stats.styleIndexNote" },
];

export type RecapCardContext = {
  summary: StatsSummary;
  topArtist: { name: string; plays: number; cover?: string | null } | null;
  topTrack: { title: string; artist: string; plays: number; cover?: string | null } | null;
  topAlbum: { name: string; plays: number; cover?: string | null } | null;
  vibeLabel: string;
  signature: string;
};

export type DrawCtx = {
  g: CanvasRenderingContext2D;
  w: number;
  h: number;
  u: number;
  pad: number;
  inset: number;
  ink: string;
  muted: string;
  accent: string;
  onAccent: string;
  paper: string;
  surface: string;
  serif: string;
  mono: string;
  year: string;
  peak: string;
  minutes: string;
  plays: string;
  img: HTMLImageElement | null;
  rows: [string, string][];
  topArtist: { name: string; plays: number; cover?: string | null } | null;
  topTrack: { title: string; artist: string; plays: number; cover?: string | null } | null;
  vibe: { label: string };
  summary: { peakHour: number };
  signature: string;
  headerY: number;
  disc: (cx: number, cy: number, r: number) => void;
  sleeve: (x: number, y: number, size: number) => void;
  yearBlock: (baseline: number, size: number) => void;
  leaderRows: (
    list: [string, string][],
    y: number,
    gap: number,
    width: number,
    valueSize: number,
    opts?: {
      x?: number;
      ink?: string;
      label?: string;
      labelAlpha?: number;
      dotAlpha?: number;
    },
  ) => void;
  footer: () => void;
  fit: (text: string, maxW: number) => string;
  sign: (
    x: number,
    baseline: number,
    maxW: number,
    color: string,
    size: number,
    align?: "left" | "right",
  ) => void;
};
