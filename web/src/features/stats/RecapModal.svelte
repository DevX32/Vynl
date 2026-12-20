<script lang="ts">
  import { Share2, X } from "lucide-svelte";
  import { t, tp, getLocale } from "@lib/i18n";
  import { fmtTotalDuration } from "@lib/util/format";
  import { resolveDisplayName } from "@lib/app/nickname.svelte";
  import { getCurrentSettings } from "@state/settings.svelte";
  import { vynl } from "@lib/api/vynl";
  import { convertFileSrc } from "@tauri-apps/api/core";
  import type { StatsSummary } from "@lib/stats/compute";
  import TrackCover from "@components/TrackCover.svelte";

  let {
    summary,
    onClose,
  }: {
    summary: StatsSummary;
    onClose: () => void;
  } = $props();

  let scroller = $state<HTMLDivElement>();
  let index = $state(0);
  let closing = $state(false);

  function close(): void {
    if (closing) return;
    closing = true;
    setTimeout(onClose, 420);
  }

  const topArtist = $derived(summary.topArtists[0] ?? null);
  const topTrack = $derived(summary.topTracks[0] ?? null);
  const topAlbum = $derived(summary.topAlbums[0] ?? null);
  const busiest = $derived(summary.busiestDay);
  const bgCover = $derived(topArtist?.cover ?? topTrack?.cover ?? topAlbum?.cover ?? null);
  const signature = $derived(resolveDisplayName(getCurrentSettings().displayName));

  const vibe = $derived.by(() => {
    const h = summary.peakHour;
    if (h < 0) return { label: t("stats.vibeAny"), sub: t("stats.vibeAnySub") };
    if (h >= 22 || h < 5) return { label: t("stats.vibeNight"), sub: t("stats.vibeNightSub") };
    if (h < 10) return { label: t("stats.vibeEarly"), sub: t("stats.vibeEarlySub") };
    if (h < 17) return { label: t("stats.vibeDay"), sub: t("stats.vibeDaySub") };
    return { label: t("stats.vibeGolden"), sub: t("stats.vibeGoldenSub") };
  });

  const minutes = $derived(Math.round(summary.seconds / 60));
  const heroQuipKey = $derived(
    summary.plays < 100
      ? "stats.heroSub1"
      : summary.plays < 1000
        ? "stats.heroSub2"
        : "stats.heroSub3",
  );
  const livedQuipKey = $derived(
    (topArtist?.plays ?? 0) < 50
      ? "stats.livedHere1"
      : (topArtist?.plays ?? 0) < 300
        ? "stats.livedHere2"
        : "stats.livedHere3",
  );
  const noSkipsQuipKey = $derived(
    (topAlbum?.plays ?? 0) < 50
      ? "stats.noSkips1"
      : (topAlbum?.plays ?? 0) < 300
        ? "stats.noSkips2"
        : "stats.noSkips3",
  );
  const slides = $derived.by(() => {
    const list: string[] = ["intro", "numbers"];
    if (topArtist) list.push("artist");
    if (topTrack) list.push("track");
    if (topAlbum) list.push("album");
    list.push("time");
    list.push("end");
    return list;
  });

  type CardStyle = "sleeve" | "ticket" | "type" | "cover" | "index";
  const CARD_W = 1080;
  const CARD_H = 1350;
  const cardStyles: { id: CardStyle; labelKey: string; noteKey: string }[] = [
    { id: "sleeve", labelKey: "stats.styleSleeve", noteKey: "stats.styleSleeveNote" },
    { id: "ticket", labelKey: "stats.styleTicket", noteKey: "stats.styleTicketNote" },
    { id: "type", labelKey: "stats.styleType", noteKey: "stats.styleTypeNote" },
    { id: "cover", labelKey: "stats.styleCover", noteKey: "stats.styleCoverNote" },
    { id: "index", labelKey: "stats.styleIndex", noteKey: "stats.styleIndexNote" },
  ];
  let shareOpen = $state(false);
  let shareStyle = $state<CardStyle>("sleeve");
  let sharePreview = $state<string | null>(null);
  let shareBusy = $state(false);

  async function loadImage(src: string): Promise<HTMLImageElement | null> {
    const remote = /^https?:\/\//i.test(src);
    let resolved = src;
    if (remote) {
      const cached = await Promise.race([
        vynl.cacheCover(src).catch(() => null),
        new Promise<null>((res) => setTimeout(() => res(null), 4000)),
      ]);
      resolved = cached ? convertFileSrc(cached) : src;
    } else if (!/^(blob:|data:|asset:|https?:\/\/)/i.test(src)) {
      resolved = convertFileSrc(src);
    }

    const load = (url: string, crossOrigin: boolean) =>
      new Promise<HTMLImageElement>((res, rej) => {
        const img = new Image();
        if (crossOrigin) img.crossOrigin = "anonymous";
        if (/^https?:\/\//i.test(url)) img.referrerPolicy = "no-referrer";
        img.onload = () => res(img);
        img.onerror = () => rej(new Error("image load failed"));
        img.src = url;
      });

    const viaBlob = async (url: string): Promise<HTMLImageElement> => {
      const blob = await fetch(url).then((r) => {
        if (!r.ok) throw new Error("cover fetch failed");
        return r.blob();
      });
      const objectUrl = URL.createObjectURL(blob);
      try {
        return await load(objectUrl, false);
      } finally {
        URL.revokeObjectURL(objectUrl);
      }
    };

    if (remote && resolved !== src) {
      try {
        return await viaBlob(resolved);
      } catch {}
    }

    try {
      return await viaBlob(resolved);
    } catch {
      if (remote) {
        try {
          return await load(src, true);
        } catch {
          return null;
        }
      }
      return null;
    }
  }

  async function renderCard(style: CardStyle): Promise<Blob | null> {
    const w = CARD_W;
    const h = CARD_H;

    await Promise.race([
      Promise.all([
        document.fonts.load('700 100px "Fraunces"'),
        document.fonts.load('italic 500 20px "Fraunces"'),
        document.fonts.load('500 20px "Geist Mono"'),
      ]),
      new Promise<void>((res) => setTimeout(res, 3000)),
    ]);

    const u = Math.min(w, h);
    const pad = Math.round(u * 0.08);
    const inset = Math.round(u * 0.034);
    const rootStyle = getComputedStyle(document.documentElement);
    const themeValue = (name: string, fallback: string): string =>
      rootStyle.getPropertyValue(name).trim() || fallback;
    const paper = themeValue("--bg-solid", "#0e0e10");
    const surface = themeValue("--surface-solid", "#131317");
    const ink = themeValue("--text", "#cad3f5");
    const muted = themeValue("--dim", "#a5adcb");
    const accent = themeValue("--accent", "#8685ef");
    const onAccent = themeValue("--accent-text", "#161128");
    const serif = '"Fraunces", Georgia, "Times New Roman", serif';
    const mono = '"Geist Mono", ui-monospace, monospace';
    const cover = topArtist?.cover ?? topTrack?.cover ?? topAlbum?.cover ?? null;
    const coverImg = cover ? await loadImage(cover) : null;

    const draw = async (img: HTMLImageElement | null): Promise<Blob | null> => {
      const c = document.createElement("canvas");
      c.width = w;
      c.height = h;
      const g = c.getContext("2d");
      if (!g) return null;
      const year = String(summary.year);
      const peak =
        summary.peakHour >= 0 ? `${String(summary.peakHour).padStart(2, "0")}:00` : "--:--";
      const minutes = Math.round(summary.seconds / 60).toLocaleString(getLocale());
      const plays = summary.plays.toLocaleString(getLocale());

      const fit = (text: string, maxW: number): string => {
        if (g.measureText(text).width <= maxW) return text;
        let out = text;
        while (out.length > 1 && g.measureText(`${out}…`).width > maxW) out = out.slice(0, -1);
        return `${out.trimEnd()}…`;
      };

      const sign = (
        x: number,
        baseline: number,
        maxW: number,
        color: string,
        size: number,
        align: "left" | "right" = "right",
      ) => {
        g.fillStyle = color;
        g.font = `italic 600 ${size}px ${serif}`;
        g.textAlign = align;
        g.fillText(fit(signature, Math.max(maxW, 0)), x, baseline);
        g.textAlign = "left";
      };

      g.fillStyle = paper;
      g.fillRect(0, 0, w, h);
      g.fillStyle = ink;
      g.globalAlpha = 0.035;
      const grains = Math.round((w * h) / 1200);
      for (let i = 0; i < grains; i++) {
        g.fillRect(Math.random() * w, Math.random() * h, 1.4, 1.4);
      }
      g.globalAlpha = 1;
      g.strokeStyle = ink;
      g.globalAlpha = 0.12;
      g.lineWidth = 1;
      g.strokeRect(inset + 0.5, inset + 0.5, w - inset * 2 - 1, h - inset * 2 - 1);
      g.globalAlpha = 1;

      const headerY = pad + Math.round(u * 0.018);
      g.fillStyle = ink;
      g.font = `700 ${Math.round(u * 0.022)}px ${mono}`;
      g.fillText("VYNL", pad, headerY);
      g.fillStyle = muted;
      g.font = `500 ${Math.round(u * 0.017)}px ${mono}`;
      g.textAlign = "right";
      g.fillText(t("stats.cardYearInSound"), w - pad, headerY);
      g.textAlign = "left";

      const disc = (cx: number, cy: number, r: number) => {
        g.save();
        g.shadowColor = "rgba(0,0,0,0.4)";
        g.shadowBlur = r * 0.3;
        g.shadowOffsetY = r * 0.1;
        g.fillStyle = "#1b1b20";
        g.beginPath();
        g.arc(cx, cy, r, 0, Math.PI * 2);
        g.fill();
        g.restore();

        g.strokeStyle = "#121215";
        g.lineWidth = 2;
        for (let rr = 3; rr < r - 1; rr += 4) {
          g.beginPath();
          g.arc(cx, cy, rr, 0, Math.PI * 2);
          g.stroke();
        }

        g.strokeStyle = "rgba(255,255,255,0.06)";
        g.lineWidth = 1;
        g.beginPath();
        g.arc(cx, cy, r - 0.5, 0, Math.PI * 2);
        g.stroke();

        const lr = r * 0.24;
        const label = g.createRadialGradient(
          cx - lr * 0.3,
          cy - lr * 0.3,
          0,
          cx - lr * 0.3,
          cy - lr * 0.3,
          lr * 1.84,
        );
        label.addColorStop(0, "#a5a4ff");
        label.addColorStop(1, "#6f6ed8");
        g.fillStyle = label;
        g.beginPath();
        g.arc(cx, cy, lr, 0, Math.PI * 2);
        g.fill();

        g.fillStyle = "#0e0e10";
        g.beginPath();
        g.arc(cx, cy, r * 0.04, 0, Math.PI * 2);
        g.fill();
      };

      const sleeve = (x: number, y: number, size: number) => {
        if (img) {
          g.save();
          g.beginPath();
          g.rect(x, y, size, size);
          g.clip();
          g.drawImage(img, x, y, size, size);
          g.restore();
        } else {
          g.fillStyle = surface;
          g.fillRect(x, y, size, size);
          g.fillStyle = accent;
          g.font = `700 ${Math.round(size * 0.3)}px ${serif}`;
          g.textAlign = "center";
          g.fillText("V", x + size / 2, y + size / 2 + size * 0.1);
          g.textAlign = "left";
        }
        g.strokeStyle = ink;
        g.globalAlpha = 0.2;
        g.lineWidth = 1;
        g.strokeRect(x + 0.5, y + 0.5, size - 1, size - 1);
        g.globalAlpha = 1;
      };

      const yearBlock = (baseline: number, size: number) => {
        g.fillStyle = ink;
        g.font = `700 ${size}px ${serif}`;
        g.fillText(year, pad, baseline);
        const tw = g.measureText(year).width;
        g.fillStyle = accent;
        g.fillRect(
          pad,
          baseline + Math.round(size * 0.1),
          Math.round(tw * 0.34),
          Math.max(4, Math.round(size * 0.018)),
        );
      };

      const leaderRows = (
        list: [string, string][],
        y: number,
        gap: number,
        width: number,
        valueSize: number,
        opts: {
          x?: number;
          ink?: string;
          label?: string;
          labelAlpha?: number;
          dotAlpha?: number;
        } = {},
      ) => {
        const x = opts.x ?? pad;
        const tone = opts.ink ?? ink;
        const labelTone = opts.label ?? muted;
        const labelAlpha = opts.labelAlpha ?? 1;
        const dotAlpha = opts.dotAlpha ?? 0.24;
        const labelSize = Math.round(u * 0.018);
        for (let i = 0; i < list.length; i++) {
          const [label, value] = list[i];
          const yy = y + i * gap;
          g.font = `500 ${labelSize}px ${mono}`;
          const labelText = label.toUpperCase();
          const lw = g.measureText(labelText).width;
          g.font = `500 ${valueSize}px ${serif}`;
          const text = fit(value, width * 0.6);
          const vw = g.measureText(text).width;
          g.fillStyle = tone;
          g.globalAlpha = dotAlpha;
          for (
            let dx = x + lw + labelSize;
            dx < x + width - vw - labelSize;
            dx += labelSize * 0.62
          ) {
            g.beginPath();
            g.arc(dx, yy - labelSize * 0.3, 1.3, 0, Math.PI * 2);
            g.fill();
          }
          g.globalAlpha = 1;
          g.font = `500 ${labelSize}px ${mono}`;
          g.fillStyle = labelTone;
          g.globalAlpha = labelAlpha;
          g.fillText(labelText, x, yy);
          g.globalAlpha = 1;
          g.font = `500 ${valueSize}px ${serif}`;
          g.fillStyle = tone;
          g.textAlign = "right";
          g.fillText(text, x + width, yy);
          g.textAlign = "left";
        }
      };

      const footer = () => {
        const lineY = h - pad - Math.round(u * 0.034);
        g.strokeStyle = ink;
        g.globalAlpha = 0.12;
        g.lineWidth = 1;
        g.beginPath();
        g.moveTo(pad, lineY);
        g.lineTo(w - pad, lineY);
        g.stroke();
        g.globalAlpha = 1;
        g.fillStyle = accent;
        g.fillRect(pad, h - pad - 7, 7, 7);
        g.fillStyle = muted;
        g.font = `500 ${Math.round(u * 0.016)}px ${mono}`;
        const vibeText = `${vibe.label.toUpperCase()} ⌁ ${t("stats.peakLabel")} ${peak}`;
        g.fillText(vibeText, pad + 16, h - pad);
        const room = w - pad * 2 - g.measureText(vibeText).width - 64;
        sign(w - pad, h - pad, room, ink, Math.round(u * 0.02));
      };

      const rows: [string, string][] = [
        [t("stats.topArtist"), topArtist?.name ?? "—"],
        [t("stats.topTrack"), topTrack?.title ?? "—"],
        [t("stats.plays"), plays],
        [t("stats.minutesLabel"), minutes],
      ];

      if (style === "sleeve") {
        yearBlock(Math.round(h * 0.235), Math.round(u * 0.26));
        const size = Math.round(u * 0.43);
        const x = pad;
        const y = Math.round(h * 0.315);
        disc(x + size + Math.round(u * 0.055), y + size / 2, Math.round(u * 0.2));
        sleeve(x, y, size);
        leaderRows(
          rows,
          Math.round(h * 0.705),
          Math.round(h * 0.052),
          w - pad * 2,
          Math.round(u * 0.034),
        );
        footer();
      } else if (style === "ticket") {
        const top = Math.round(h * 0.145);
        const bottom = h - pad;
        g.fillStyle = accent;
        g.fillRect(pad, top, w - pad * 2, bottom - top);

        const tear = top + Math.round(u * 0.36);
        g.fillStyle = paper;
        g.beginPath();
        g.arc(pad, tear, Math.round(u * 0.016), 0, Math.PI * 2);
        g.fill();
        g.beginPath();
        g.arc(w - pad, tear, Math.round(u * 0.016), 0, Math.PI * 2);
        g.fill();

        g.strokeStyle = onAccent;
        g.globalAlpha = 0.3;
        g.lineWidth = 2;
        g.setLineDash([6, 9]);
        g.beginPath();
        g.moveTo(pad + 26, tear);
        g.lineTo(w - pad - 26, tear);
        g.stroke();
        g.setLineDash([]);
        g.globalAlpha = 1;

        const inner = pad + 28;
        g.fillStyle = onAccent;
        g.globalAlpha = 0.6;
        g.font = `700 ${Math.round(u * 0.018)}px ${mono}`;
        g.fillText(t("stats.admitOne"), inner, top + Math.round(u * 0.05));
        g.textAlign = "right";
        g.fillText(t("stats.oneNightOnly"), w - inner, top + Math.round(u * 0.05));
        g.textAlign = "left";
        g.globalAlpha = 1;

        let yearSize = Math.round(u * 0.28);
        g.font = `700 ${yearSize}px ${serif}`;
        while (g.measureText(year).width > w - pad * 2 - 56 && yearSize > 80) {
          yearSize -= 4;
          g.font = `700 ${yearSize}px ${serif}`;
        }
        g.fillStyle = onAccent;
        g.fillText(year, inner, top + Math.round(u * 0.315));

        leaderRows(
          rows,
          top + Math.round(u * 0.46),
          Math.round(u * 0.093),
          w - pad * 2 - 56,
          Math.round(u * 0.038),
          { x: inner, ink: onAccent, label: onAccent, labelAlpha: 0.65, dotAlpha: 0.3 },
        );

        const stub = top + Math.round(u * 0.79);
        g.fillStyle = paper;
        g.beginPath();
        g.arc(pad, stub, Math.round(u * 0.016), 0, Math.PI * 2);
        g.fill();
        g.beginPath();
        g.arc(w - pad, stub, Math.round(u * 0.016), 0, Math.PI * 2);
        g.fill();

        g.strokeStyle = onAccent;
        g.globalAlpha = 0.3;
        g.lineWidth = 2;
        g.setLineDash([6, 9]);
        g.beginPath();
        g.moveTo(pad + 26, stub);
        g.lineTo(w - pad - 26, stub);
        g.stroke();
        g.setLineDash([]);
        g.globalAlpha = 1;

        for (let i = 0; i < 24; i++) {
          g.fillStyle = onAccent;
          g.globalAlpha = 0.75;
          g.fillRect(w - pad - 230 + i * 7, stub + 50, i % 3 === 0 ? 3 : 1.5, 76);
        }
        g.globalAlpha = 1;

        const stubLabel = stub + Math.round(u * 0.055);
        const stubValue = stub + Math.round(u * 0.112);
        g.fillStyle = onAccent;
        g.globalAlpha = 0.6;
        g.font = `700 ${Math.round(u * 0.016)}px ${mono}`;
        g.fillText(t("stats.vibeLabel"), inner, stubLabel);
        g.fillText(t("stats.peakLabel"), inner + Math.round(u * 0.3), stubLabel);
        g.globalAlpha = 1;
        g.font = `500 ${Math.round(u * 0.03)}px ${serif}`;
        g.fillText(fit(vibe.label.toUpperCase(), Math.round(u * 0.26)), inner, stubValue);
        g.fillText(peak, inner + Math.round(u * 0.3), stubValue);
        sign(
          w - pad - 28,
          bottom - Math.round(u * 0.02),
          w - pad * 2 - 56,
          onAccent,
          Math.round(u * 0.026),
        );
      } else if (style === "type") {
        let yearSize = Math.round(u * 0.42);
        g.font = `700 ${yearSize}px ${serif}`;
        while (g.measureText(year).width > w - pad * 2 && yearSize > 100) {
          yearSize -= 4;
          g.font = `700 ${yearSize}px ${serif}`;
        }
        const baseline = Math.round(h * 0.35);
        g.fillStyle = ink;
        g.fillText(year, pad, baseline);
        g.fillStyle = accent;
        g.fillRect(
          pad,
          baseline + Math.round(yearSize * 0.08),
          g.measureText(year).width,
          Math.max(5, Math.round(u * 0.006)),
        );

        g.fillStyle = muted;
        g.font = `500 ${Math.round(u * 0.017)}px ${mono}`;
        g.fillText(t("stats.topArtist").toUpperCase(), pad, Math.round(h * 0.47));
        g.fillStyle = ink;
        g.font = `700 ${Math.round(u * 0.052)}px ${serif}`;
        g.fillText(fit(topArtist?.name ?? "—", w - pad * 2), pad, Math.round(h * 0.525));

        g.fillStyle = muted;
        g.font = `500 ${Math.round(u * 0.017)}px ${mono}`;
        g.fillText(t("stats.topTrack").toUpperCase(), pad, Math.round(h * 0.6));
        g.fillStyle = ink;
        g.font = `italic 500 ${Math.round(u * 0.036)}px ${serif}`;
        g.fillText(fit(topTrack?.title ?? "—", w - pad * 2), pad, Math.round(h * 0.65));

        const lineY = Math.round(h * 0.735);
        g.strokeStyle = ink;
        g.globalAlpha = 0.12;
        g.lineWidth = 1;
        g.beginPath();
        g.moveTo(pad, lineY);
        g.lineTo(w - pad, lineY);
        g.stroke();
        g.globalAlpha = 1;

        const colW = Math.round((w - pad * 2) / 2);
        const stat = (label: string, value: string, x: number) => {
          g.fillStyle = muted;
          g.font = `500 ${Math.round(u * 0.017)}px ${mono}`;
          g.fillText(label, x, Math.round(h * 0.79));
          g.fillStyle = ink;
          g.font = `500 ${Math.round(u * 0.085)}px ${serif}`;
          g.fillText(value, x, Math.round(h * 0.875));
        };
        stat(t("stats.plays").toUpperCase(), plays, pad);
        stat(t("stats.minutesLabel").toUpperCase(), minutes, pad + colW);

        g.fillStyle = accent;
        g.fillRect(pad, h - pad - 7, 7, 7);
        g.fillStyle = muted;
        g.font = `500 ${Math.round(u * 0.016)}px ${mono}`;
        const vibeText = `${vibe.label.toUpperCase()} ⌁ ${t("stats.peakLabel")} ${peak}`;
        g.fillText(vibeText, pad + 16, h - pad);
        const room = w - pad * 2 - g.measureText(vibeText).width - 64;
        sign(w - pad, h - pad, room, ink, Math.round(u * 0.02));
      } else if (style === "cover") {
        const photoH = Math.round(h * 0.72);
        if (img && img.naturalWidth > 0) {
          const scale = Math.max(w / img.naturalWidth, photoH / img.naturalHeight);
          const dw = img.naturalWidth * scale;
          const dh = img.naturalHeight * scale;
          g.drawImage(img, (w - dw) / 2, (photoH - dh) / 2, dw, dh);
        } else {
          g.fillStyle = surface;
          g.fillRect(0, 0, w, photoH);
          disc(w + Math.round(u * 0.05), Math.round(photoH * 0.52), Math.round(u * 0.34));
        }
        g.fillStyle = "rgba(8,8,10,0.24)";
        g.fillRect(0, 0, w, photoH);
        const topScrim = g.createLinearGradient(0, 0, 0, Math.round(photoH * 0.45));
        topScrim.addColorStop(0, "rgba(8,8,10,0.6)");
        topScrim.addColorStop(1, "rgba(8,8,10,0)");
        g.fillStyle = topScrim;
        g.fillRect(0, 0, w, Math.round(photoH * 0.45));

        const light = "#cad3f5";
        g.fillStyle = light;
        g.font = `700 ${Math.round(u * 0.022)}px ${mono}`;
        g.fillText("VYNL", pad, headerY);
        g.globalAlpha = 0.72;
        g.font = `500 ${Math.round(u * 0.017)}px ${mono}`;
        g.textAlign = "right";
        g.fillText(t("stats.cardYearInSound"), w - pad, headerY);
        g.textAlign = "left";
        g.globalAlpha = 1;

        let yearSize = Math.round(u * 0.3);
        g.font = `700 ${yearSize}px ${serif}`;
        while (g.measureText(year).width > w - pad * 2 && yearSize > 100) {
          yearSize -= 4;
          g.font = `700 ${yearSize}px ${serif}`;
        }
        const baseline = Math.round(h * 0.315);
        g.fillStyle = light;
        g.fillText(year, pad, baseline);
        g.fillStyle = accent;
        g.fillRect(
          pad,
          baseline + Math.round(yearSize * 0.1),
          Math.round(g.measureText(year).width * 0.34),
          Math.max(5, Math.round(u * 0.007)),
        );

        g.fillStyle = paper;
        g.fillRect(0, photoH, w, h - photoH);
        g.fillStyle = accent;
        g.fillRect(0, photoH, w, Math.round(u * 0.003));

        const colX = pad + Math.round((w - pad * 2) * 0.54);
        const label = (text: string, x: number, y: number) => {
          g.fillStyle = muted;
          g.font = `500 ${Math.round(u * 0.016)}px ${mono}`;
          g.fillText(text, x, y);
        };
        label(t("stats.topArtist").toUpperCase(), pad, photoH + Math.round(u * 0.05));
        label(t("stats.topTrack").toUpperCase(), pad, photoH + Math.round(u * 0.143));
        label(t("stats.plays").toUpperCase(), colX, photoH + Math.round(u * 0.05));
        label(t("stats.minutesLabel").toUpperCase(), colX, photoH + Math.round(u * 0.143));

        g.fillStyle = ink;
        g.font = `500 ${Math.round(u * 0.032)}px ${serif}`;
        g.fillText(
          fit(topArtist?.name ?? "—", colX - pad - 24),
          pad,
          photoH + Math.round(u * 0.092),
        );
        g.font = `italic 500 ${Math.round(u * 0.026)}px ${serif}`;
        g.fillText(
          fit(topTrack?.title ?? "—", colX - pad - 24),
          pad,
          photoH + Math.round(u * 0.185),
        );

        g.font = `500 ${Math.round(u * 0.042)}px ${serif}`;
        g.textAlign = "right";
        g.fillText(plays, w - pad, photoH + Math.round(u * 0.092));
        g.fillText(minutes, w - pad, photoH + Math.round(u * 0.185));
        g.textAlign = "left";

        g.fillStyle = accent;
        g.fillRect(pad, h - pad - 7, 7, 7);
        g.fillStyle = muted;
        g.font = `500 ${Math.round(u * 0.015)}px ${mono}`;
        const vibeText = `${vibe.label.toUpperCase()} ⌁ ${t("stats.peakLabel")} ${peak}`;
        g.fillText(vibeText, pad + 16, h - pad);
        const room = w - pad * 2 - g.measureText(vibeText).width - 64;
        sign(w - pad, h - pad, room, ink, Math.round(u * 0.019));
      } else {
        g.strokeStyle = ink;
        g.globalAlpha = 0.055;
        g.lineWidth = 1;
        const step = Math.round(u * 0.045);
        const gridTop = headerY + Math.round(u * 0.04);
        for (let gy = gridTop; gy < h - pad; gy += step) {
          g.beginPath();
          g.moveTo(pad, gy);
          g.lineTo(w - pad, gy);
          g.stroke();
        }
        for (let gx = pad + step; gx < w - pad; gx += step) {
          g.beginPath();
          g.moveTo(gx, gridTop);
          g.lineTo(gx, h - pad);
          g.stroke();
        }
        g.globalAlpha = 1;

        g.fillStyle = accent;
        g.fillRect(
          pad - Math.round(u * 0.016),
          gridTop,
          Math.max(2, Math.round(u * 0.002)),
          h - pad - gridTop,
        );

        const size = Math.round(u * 0.23);
        const sx = w - pad - size;
        const sy = Math.round(h * 0.2);
        sleeve(sx, sy, size);

        g.save();
        g.translate(sx + Math.round(size * 0.2), sy);
        g.rotate(-0.14);
        g.fillStyle = "rgba(255,255,255,0.16)";
        g.fillRect(-Math.round(size * 0.14), -12, Math.round(size * 0.28), 24);
        g.restore();
        g.save();
        g.translate(sx + size - Math.round(size * 0.2), sy + size);
        g.rotate(-0.14);
        g.fillStyle = "rgba(255,255,255,0.16)";
        g.fillRect(-Math.round(size * 0.14), -12, Math.round(size * 0.28), 24);
        g.restore();

        yearBlock(Math.round(h * 0.345), Math.round(u * 0.24));

        g.fillStyle = accent;
        g.font = `700 ${Math.round(u * 0.016)}px ${mono}`;
        g.fillText(t("stats.yearInNumbers"), pad, Math.round(h * 0.505));

        const ledger = (list: [string, string][], y: number, gap: number, valueSize: number) => {
          const labelSize = Math.round(u * 0.017);
          for (let i = 0; i < list.length; i++) {
            const [label, value] = list[i];
            const yy = y + i * gap;
            g.strokeStyle = ink;
            g.globalAlpha = 0.16;
            g.lineWidth = 1;
            g.beginPath();
            g.moveTo(pad, yy + Math.round(u * 0.018));
            g.lineTo(w - pad, yy + Math.round(u * 0.018));
            g.stroke();
            g.globalAlpha = 1;
            g.fillStyle = muted;
            g.font = `500 ${labelSize}px ${mono}`;
            g.fillText(label.toUpperCase(), pad, yy);
            g.fillStyle = ink;
            g.font = `500 ${valueSize}px ${serif}`;
            g.textAlign = "right";
            g.fillText(fit(value, w - pad * 2 - 220), w - pad, yy);
            g.textAlign = "left";
          }
        };
        ledger(rows, Math.round(h * 0.56), Math.round(h * 0.078), Math.round(u * 0.03));

        g.fillStyle = muted;
        g.font = `500 ${Math.round(u * 0.014)}px ${mono}`;
        g.textAlign = "right";
        g.fillText(t("stats.signed"), w - pad, Math.round(h * 0.845));
        g.textAlign = "left";
        sign(w - pad, Math.round(h * 0.89), Math.round(u * 0.7), ink, Math.round(u * 0.04));

        g.fillStyle = accent;
        g.fillRect(pad, h - pad - 7, 7, 7);
        g.fillStyle = muted;
        g.font = `500 ${Math.round(u * 0.015)}px ${mono}`;
        g.fillText(
          `${vibe.label.toUpperCase()} ⌁ ${t("stats.peakLabel")} ${peak}`,
          pad + 16,
          h - pad,
        );
        g.textAlign = "right";
        g.fillText("01 / 01", w - pad, h - pad);
        g.textAlign = "left";
      }

      return await new Promise<Blob | null>((res) => c.toBlob(res, "image/png"));
    };

    try {
      return await draw(coverImg);
    } catch (err) {
      if (coverImg && err instanceof DOMException && err.name === "SecurityError") {
        console.warn("share card cover tainted canvas, rendering without cover");
        return await draw(null);
      }
      throw err;
    }
  }

  let renderSeq = 0;

  async function refreshPreview(): Promise<void> {
    const seq = ++renderSeq;
    shareBusy = true;
    if (sharePreview) URL.revokeObjectURL(sharePreview);
    sharePreview = null;
    try {
      const blob = await renderCard(shareStyle);
      if (seq !== renderSeq || !shareOpen) return;
      if (blob) sharePreview = URL.createObjectURL(blob);
    } catch (err) {
      console.warn("share card render failed:", err);
      if (seq !== renderSeq || !shareOpen) return;
      sharePreview = null;
    } finally {
      if (seq === renderSeq) shareBusy = false;
    }
  }

  async function openShare(): Promise<void> {
    if (shareOpen || shareBusy) return;
    shareOpen = true;
    await refreshPreview();
  }

  async function pickStyle(style: CardStyle): Promise<void> {
    shareStyle = style;
    await refreshPreview();
  }

  function closeShare(): void {
    renderSeq++;
    shareOpen = false;
    if (sharePreview) {
      URL.revokeObjectURL(sharePreview);
      sharePreview = null;
    }
  }

  async function saveShare(): Promise<void> {
    shareBusy = true;
    try {
      const blob = await renderCard(shareStyle);
      if (!blob) return;
      const name = `vynl-recap-${summary.year}-${shareStyle}.png`;
      const picker = (
        window as unknown as {
          showSaveFilePicker?: (opts: unknown) => Promise<{
            createWritable: () => Promise<{
              write: (d: Blob) => Promise<void>;
              close: () => Promise<void>;
            }>;
          }>;
        }
      ).showSaveFilePicker;
      if (picker) {
        const handle = await picker({
          suggestedName: name,
          types: [{ description: "PNG image", accept: { "image/png": [".png"] } }],
        });
        const writable = await handle.createWritable();
        await writable.write(blob);
        await writable.close();
      } else {
        const a = document.createElement("a");
        a.href = URL.createObjectURL(blob);
        a.download = name;
        a.click();
        setTimeout(() => URL.revokeObjectURL(a.href), 4000);
      }
    } catch (err) {
      if (!(err instanceof DOMException && err.name === "AbortError")) {
        console.warn("share card save failed:", err);
      }
    } finally {
      shareBusy = false;
    }
  }

  function onScroll(): void {
    if (!scroller) return;
    const h = scroller.clientHeight || 1;
    index = Math.round(scroller.scrollTop / h);
  }

  function go(i: number): void {
    if (!scroller) return;
    scroller.scrollTo({ top: i * scroller.clientHeight, behavior: "smooth" });
  }

  function onKeydown(event: KeyboardEvent): void {
    if (event.key === "Escape") {
      event.preventDefault();
      if (shareOpen) closeShare();
      else close();
      return;
    }
    if (shareOpen) return;
    if (event.key === "ArrowDown" || event.key === "ArrowRight") {
      event.preventDefault();
      go(Math.min(index + 1, slides.length - 1));
    }
    if (event.key === "ArrowUp" || event.key === "ArrowLeft") {
      event.preventDefault();
      go(Math.max(index - 1, 0));
    }
  }

  function fmtMonth(date: string): string {
    const [year, month, day] = date.split("-").map(Number);
    return new Date(year, month - 1, day).toLocaleDateString(getLocale(), {
      month: "long",
      day: "numeric",
    });
  }

  function share(plays: number): string {
    const pct = summary.plays > 0 ? Math.round((plays / summary.plays) * 100) : 0;
    return t("stats.share", { pct: String(pct) });
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div
  class="recap"
  class:closing
  role="dialog"
  aria-modal="true"
  aria-label={t("stats.recapTitle", { year: summary.year })}
>
  <div class="bg" aria-hidden="true">
    {#if bgCover}
      <TrackCover src={bgCover} eager />
    {/if}
    <div class="bg-scrim"></div>
    <div class="bg-noise"></div>
  </div>

  <header class="chrome">
    <div class="chrome-left">
      <span class="mono chrome-label">VYNL // RECAP</span>
    </div>
    <span></span>
  </header>

  <div class="scroller" bind:this={scroller} onscroll={onScroll}>
    <section class="panel hero">
      <div class="vinyl-decor" aria-hidden="true">
        <div class="vinyl-disc">
          <div class="vinyl-label"></div>
          <div class="vinyl-hole"></div>
        </div>
      </div>
      <p class="eyebrow mono">{t("stats.heroEyebrow")}</p>
      <h1 class="mega display">
        <span class="mega-line">{summary.year}</span>
        <span class="mega-line stroke">{t("stats.recapWord")}</span>
      </h1>
      <p class="hero-sub">{t(heroQuipKey)}</p>
      <span class="hero-hint mono" class:gone={index !== 0} aria-hidden="true">
        {t("stats.scroll")}
      </span>
    </section>

    <section class="panel numbers">
      <p class="eyebrow mono">{t("stats.damageReport")}</p>
      <div class="big-stats">
        <div class="big-stat">
          <span class="big-num display">{summary.plays.toLocaleString(getLocale())}</span>
          <span class="big-label mono">{t("stats.plays")}</span>
        </div>
        <div class="big-stat">
          <span class="big-num display">{minutes.toLocaleString(getLocale())}</span>
          <span class="big-label mono">{t("stats.minutesLabel")}</span>
        </div>
        <div class="big-stat">
          <span class="big-num display">{fmtTotalDuration(summary.seconds)}</span>
          <span class="big-label mono">{t("stats.ofYourLife")}</span>
        </div>
      </div>
      <p class="quip">
        {(() => {
          const hours = Math.max(1, Math.round(summary.seconds / 3600));
          const key =
            hours < 10
              ? "stats.grassQuip1"
              : hours < 50
                ? "stats.grassQuip2"
                : hours < 200
                  ? "stats.grassQuip3"
                  : "stats.grassQuip4";
          return t(key, { hours });
        })()}
      </p>
    </section>

    {#if topArtist}
      <section class="panel feature">
        <div class="feature-art" class:placeholder={!topArtist.cover}>
          {#if topArtist.cover}
            <TrackCover src={topArtist.cover} eager />
          {:else}
            <span class="glyph display">
              {topArtist.name.trim().charAt(0).toUpperCase() || "-"}
            </span>
          {/if}
        </div>
        <div class="feature-copy">
          <p class="eyebrow mono">{t("stats.yourPerson")}</p>
          <h2 class="feature-title display">{topArtist.name}</h2>
          <p class="feature-meta mono">{share(topArtist.plays)}</p>
          <p class="feature-note">{t(livedQuipKey)}</p>
        </div>
      </section>
    {/if}

    {#if topTrack}
      <section class="panel feature flip">
        <div class="feature-art">
          <TrackCover src={topTrack.cover} eager />
        </div>
        <div class="feature-copy">
          <p class="eyebrow mono">{t("stats.onRepeat")}</p>
          <h2 class="feature-title display">{topTrack.title}</h2>
          <p class="feature-sub">{topTrack.artist}</p>
          <p class="feature-meta mono">
            {tp("stats.playsCount", topTrack.plays, { n: topTrack.plays })}
          </p>
        </div>
      </section>
    {/if}

    {#if topAlbum}
      <section class="panel feature">
        <div class="feature-art">
          <TrackCover src={topAlbum.cover} eager />
        </div>
        <div class="feature-copy">
          <p class="eyebrow mono">{t("stats.albumEra")}</p>
          <h2 class="feature-title display">{topAlbum.name}</h2>
          <p class="feature-meta mono">{share(topAlbum.plays)}</p>
          <p class="feature-note">{t(noSkipsQuipKey)}</p>
        </div>
      </section>
    {/if}

    <section class="panel time">
      <p class="eyebrow mono">{t("stats.yourClock")}</p>
      <div class="time-grid">
        <div class="time-card">
          <span class="time-big display">
            {summary.peakHour >= 0
              ? `${summary.peakHour % 12 || 12} ${summary.peakHour < 12 ? "AM" : "PM"}`
              : "--:--"}
          </span>
          <span class="time-label mono">{t("stats.recapHour")}</span>
        </div>
        <div class="time-card accent">
          <span class="time-big display">{vibe.label}</span>
          <span class="time-label mono">{vibe.sub}</span>
        </div>
        <div class="time-card">
          <span class="time-big display">{busiest ? fmtMonth(busiest.date) : "—"}</span>
          <span class="time-label mono">
            {busiest
              ? tp("stats.playsCount", busiest.plays, { n: busiest.plays })
              : t("stats.recapDay")}
          </span>
        </div>
      </div>
      <div class="bars" aria-hidden="true">
        {#each summary.hours as count, h}
          {@const max = Math.max(...summary.hours, 1)}
          <div class="bar-wrap">
            <div
              class="bar"
              style="height:{count > 0 ? Math.max(4, (count / max) * 100) : 0}%"
              class:peak={h === summary.peakHour}
            ></div>
          </div>
        {/each}
      </div>
      <div class="bar-labels mono" aria-hidden="true">
        <span>00</span><span>06</span><span>12</span><span>18</span><span>23</span>
      </div>
    </section>

    <section class="panel end">
      <p class="eyebrow mono">vynl {summary.year}</p>
      <h2 class="end-title display">
        {t("stats.sameTime")}<br /><span class="stroke">{t("stats.nextYear")}</span>
      </h2>
      <div class="end-actions">
        <button class="done-btn" onclick={close}>{t("stats.done")}</button>
        <button class="share-btn" onclick={() => void openShare()}>
          <Share2 size={15} stroke-width={1.6} />
          <span>{t("stats.shareCta")}</span>
        </button>
      </div>
    </section>
  </div>

  <div class="dots" aria-hidden="true">
    {#each slides as _, i}
      <button
        class="dot"
        class:active={i === index}
        onclick={() => go(i)}
        tabindex="-1"
        aria-label={t("stats.slide", { n: i + 1 })}
      ></button>
    {/each}
  </div>

  {#if shareOpen}
    <div class="share" role="dialog" aria-modal="true" aria-label={t("stats.shareCta")}>
      <div class="share-stage">
        <div class="share-frame" class:busy={shareBusy}>
          {#if sharePreview}
            <img src={sharePreview} alt={t("stats.shareAlt")} />
          {/if}
          {#if shareBusy}
            <span class="share-rendering mono">{t("stats.rendering")}</span>
          {/if}
        </div>
      </div>
      <aside class="share-side">
        <button
          class="share-close close-btn icon-btn"
          onclick={closeShare}
          aria-label={t("common.close")}
        >
          <X size={12} stroke-width={1.6} />
        </button>
        <p class="share-eyebrow mono">{t("stats.shareYourYear")}</p>
        <h2 class="share-heading display">{t("stats.shareHeading")}</h2>
        <p class="share-copy">{t("stats.shareCopy")}</p>
        <div class="share-formats">
          {#each cardStyles as s}
            <button
              class="format"
              class:active={shareStyle === s.id}
              onclick={() => void pickStyle(s.id)}
              aria-label={t(s.labelKey)}
            >
              <span class="format-shape {s.id}" aria-hidden="true">
                {#if s.id === "type"}Aa{/if}
              </span>
              <span class="format-label">{t(s.labelKey)}</span>
              <span class="format-note mono">{t(s.noteKey)}</span>
            </button>
          {/each}
        </div>
        <button class="share-save" onclick={() => void saveShare()} disabled={shareBusy}>
          {shareBusy ? t("stats.renderingNow") : t("stats.saveImage")}
        </button>
      </aside>
    </div>
  {/if}
</div>

<style>
  .recap {
    position: fixed;
    inset: 0;
    z-index: 1000;
    background: #08080a;
    color: var(--text);
    overflow: hidden;
    animation: recap-in 0.75s cubic-bezier(0.16, 1, 0.3, 1) both;
  }
  .recap.closing {
    animation: recap-out 0.42s cubic-bezier(0.4, 0, 1, 1) both;
    pointer-events: none;
  }
  @keyframes recap-in {
    from {
      opacity: 0;
      transform: scale(1.03);
      filter: blur(10px) saturate(0.2);
    }
    to {
      opacity: 1;
      transform: none;
      filter: none;
    }
  }
  @keyframes recap-out {
    from {
      opacity: 1;
      transform: none;
      filter: none;
    }
    to {
      opacity: 0;
      transform: scale(1.02) translateY(20px);
      filter: blur(8px);
    }
  }
  .bg {
    position: absolute;
    inset: 0;
    z-index: 0;
  }
  .bg :global(.track-cover) {
    width: 100%;
    height: 100%;
    --cover-size: 100%;
  }
  .bg :global(img) {
    width: 100%;
    height: 100%;
    object-fit: cover;
    filter: blur(60px) saturate(0.6) brightness(0.35);
    transform: scale(1.2);
  }
  .bg-scrim {
    position: absolute;
    inset: 0;
    background:
      radial-gradient(
        ellipse 80% 60% at 50% 0%,
        color-mix(in srgb, var(--accent) 18%, transparent),
        transparent 70%
      ),
      linear-gradient(180deg, rgba(8, 8, 10, 0.3) 0%, rgba(8, 8, 10, 0.75) 100%);
  }
  .bg-noise {
    position: absolute;
    inset: 0;
    opacity: 0.06;
    background-image: url("data:image/svg+xml,%3Csvg viewBox='0 0 200 200' xmlns='http://www.w3.org/2000/svg'%3E%3Cfilter id='n'%3E%3CfeTurbulence type='fractalNoise' baseFrequency='0.9' numOctaves='4' stitchTiles='stitch'/%3E%3C/filter%3E%3Crect width='100%25' height='100%25' filter='url(%23n)'/%3E%3C/svg%3E");
  }
  .chrome {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    z-index: 5;
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    padding: 18px 24px;
    pointer-events: none;
  }
  .chrome > * {
    pointer-events: auto;
  }
  .chrome-left {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .chrome-label {
    font-size: 10px;
    letter-spacing: 0.22em;
    color: var(--dim);
  }
  .scroller {
    position: relative;
    z-index: 2;
    height: 100%;
    overflow-y: auto;
    scroll-snap-type: y mandatory;
    scroll-behavior: smooth;
    scrollbar-width: none;
  }
  .scroller::-webkit-scrollbar {
    display: none;
  }
  .panel {
    min-height: 100%;
    scroll-snap-align: start;
    display: flex;
    flex-direction: column;
    justify-content: center;
    padding: 90px max(24px, 8vw) 70px;
    box-sizing: border-box;
  }
  .eyebrow {
    font-size: 10px;
    letter-spacing: 0.28em;
    text-transform: uppercase;
    color: var(--accent);
    margin: 0 0 18px;
    animation: rise 0.7s 0.15s cubic-bezier(0.16, 1, 0.3, 1) both;
  }
  .hero {
    align-items: flex-start;
    position: relative;
  }
  .vinyl-decor {
    position: absolute;
    right: max(24px, 6vw);
    top: 50%;
    transform: translateY(-50%);
    width: min(34vw, 420px);
    aspect-ratio: 1;
    opacity: 0.55;
    pointer-events: none;
  }
  .vinyl-disc {
    width: 100%;
    height: 100%;
    border-radius: 50%;
    background:
      radial-gradient(
        circle at center,
        #8685ef 0 10%,
        #1a1a1f 10.5%,
        #1a1a1f 11%,
        transparent 11.5%
      ),
      repeating-radial-gradient(circle at center, #1b1b20 0 2px, #121215 2px 4px);
    box-shadow:
      0 0 0 1px rgba(255, 255, 255, 0.06),
      0 20px 60px rgba(0, 0, 0, 0.4);
    position: relative;
    animation: spin 18s linear infinite;
  }
  .vinyl-label {
    position: absolute;
    inset: 38%;
    border-radius: 50%;
    background: radial-gradient(circle at 35% 35%, #a5a4ff, #6f6ed8);
  }
  .vinyl-hole {
    position: absolute;
    left: 50%;
    top: 50%;
    width: 4%;
    height: 4%;
    transform: translate(-50%, -50%);
    border-radius: 50%;
    background: #0e0e10;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  @media (max-width: 760px) {
    .vinyl-decor {
      width: min(44vw, 220px);
      right: -8vw;
      opacity: 0.35;
    }
  }
  .mega {
    margin: 0;
    line-height: 0.82;
    letter-spacing: -0.05em;
  }
  .mega-line {
    display: block;
    font-size: clamp(88px, 18vw, 240px);
    color: var(--text);
    animation: slam 0.9s cubic-bezier(0.16, 1, 0.3, 1) both;
  }
  .mega-line.stroke {
    color: transparent;
    -webkit-text-stroke: 1.5px color-mix(in srgb, var(--text) 55%, transparent);
    animation-delay: 0.1s;
  }
  @keyframes slam {
    from {
      opacity: 0;
      transform: translateY(70px) skewY(3deg);
      filter: blur(6px);
    }
    to {
      opacity: 1;
      transform: none;
      filter: none;
    }
  }
  .hero-sub {
    margin: 28px 0 0;
    font-size: 15px;
    color: var(--dim);
    letter-spacing: 0.01em;
    animation: rise 0.8s 0.25s cubic-bezier(0.16, 1, 0.3, 1) both;
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(18px);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }
  .hero-hint {
    position: absolute;
    left: 50%;
    bottom: 34px;
    transform: translateX(-50%);
    font-size: 9px;
    letter-spacing: 0.26em;
    text-transform: uppercase;
    color: rgb(255 255 255 / 0.42);
    pointer-events: none;
    opacity: 1;
    transition: opacity 0.4s ease;
  }

  .hero-hint.gone {
    opacity: 0;
  }

  .big-stats {
    display: flex;
    flex-wrap: wrap;
    gap: 28px 56px;
    margin: 10px 0 30px;
  }
  .big-stat {
    min-width: 140px;
  }
  .big-num {
    display: block;
    font-size: clamp(42px, 7vw, 96px);
    line-height: 0.95;
    letter-spacing: -0.03em;
    color: var(--text);
  }
  .big-label {
    display: block;
    margin-top: 10px;
    font-size: 10px;
    letter-spacing: 0.2em;
    text-transform: uppercase;
    color: var(--faint);
  }
  .quip {
    margin: 0;
    font-size: 14px;
    color: var(--dim);
    max-width: 420px;
    line-height: 1.6;
  }
  .feature {
    flex-direction: row;
    align-items: center;
    gap: clamp(24px, 5vw, 72px);
  }
  .feature.flip {
    flex-direction: row-reverse;
  }
  .feature-art {
    width: min(38vw, 420px);
    min-width: 200px;
    aspect-ratio: 1;
    flex-shrink: 0;
    border-radius: 2px;
    overflow: hidden;
    background: var(--surface);
    --cover-size: 100%;
  }
  .feature-art :global(.track-cover) {
    width: 100%;
    height: 100%;
  }
  .feature-art :global(img) {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .feature-art.placeholder {
    display: grid;
    place-items: center;
  }
  .glyph {
    font-size: 120px;
    color: var(--accent);
    line-height: 1;
  }
  .feature-copy {
    min-width: 0;
    max-width: 640px;
  }
  .feature-title {
    margin: 0;
    font-size: clamp(36px, 6vw, 88px);
    line-height: 0.95;
    letter-spacing: -0.03em;
    color: var(--text);
    overflow-wrap: anywhere;
  }
  .feature-sub {
    margin: 14px 0 0;
    font-size: 18px;
    color: var(--dim);
  }
  .feature-meta {
    margin: 18px 0 0;
    font-size: 10px;
    letter-spacing: 0.18em;
    text-transform: uppercase;
    color: var(--faint);
  }
  .feature-note {
    margin: 18px 0 0;
    font-size: 14px;
    color: var(--dim);
    font-style: italic;
  }
  .time-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 16px;
    margin: 10px 0 32px;
    width: min(100%, 980px);
  }
  .time-card {
    padding: 22px 0;
    border-top: 1px solid var(--line-strong);
  }
  .time-card.accent .time-big {
    color: var(--accent);
  }
  .time-big {
    display: block;
    font-size: clamp(28px, 4.5vw, 64px);
    line-height: 1;
    letter-spacing: -0.02em;
    color: var(--text);
    overflow-wrap: anywhere;
  }
  .time-label {
    display: block;
    margin-top: 12px;
    font-size: 10px;
    letter-spacing: 0.16em;
    text-transform: uppercase;
    color: var(--faint);
    line-height: 1.6;
  }
  .bars {
    display: grid;
    grid-template-columns: repeat(24, 1fr);
    gap: 4px;
    align-items: end;
    height: 120px;
    width: min(100%, 980px);
  }
  .bar-wrap {
    height: 100%;
    display: flex;
    align-items: flex-end;
  }
  .bar {
    width: 100%;
    background: rgba(255, 255, 255, 0.12);
    border-radius: 1px;
    min-height: 2px;
    transition: height 0.3s ease;
  }
  .bar.peak {
    background: var(--accent);
    box-shadow: 0 0 18px color-mix(in srgb, var(--accent) 40%, transparent);
  }
  .bar-labels {
    display: flex;
    justify-content: space-between;
    width: min(100%, 980px);
    margin-top: 10px;
    font-size: 9px;
    letter-spacing: 0.1em;
    color: var(--faint);
  }
  .end-title {
    margin: 0;
    font-size: clamp(52px, 9vw, 140px);
    line-height: 0.88;
    letter-spacing: -0.04em;
    color: var(--text);
  }
  .stroke {
    color: transparent;
    -webkit-text-stroke: 1.5px color-mix(in srgb, var(--text) 55%, transparent);
  }
  .done-btn {
    margin-top: 36px;
    align-self: flex-start;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    padding: 14px 24px;
    background: var(--text);
    color: #0e0e10;
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.16em;
    text-transform: uppercase;
    cursor: pointer;
    transition:
      background 0.2s ease,
      color 0.2s ease,
      border-color 0.2s ease,
      transform 0.15s ease;
  }
  .done-btn:hover {
    background: var(--accent);
    color: #0e0e10;
  }
  .done-btn:active {
    transform: scale(0.98);
  }
  .end-actions {
    display: flex;
    gap: 12px;
    align-items: center;
    margin-top: 36px;
    flex-wrap: wrap;
  }
  .end-actions .done-btn {
    margin-top: 0;
  }
  .share-btn {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    padding: 14px 24px;
    background: transparent;
    color: var(--text);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.16em;
    text-transform: uppercase;
    cursor: pointer;
    transition:
      background 0.2s ease,
      border-color 0.2s ease,
      color 0.2s ease,
      transform 0.15s ease;
  }
  .share-btn:hover {
    background: var(--surface);
    border-color: var(--dim);
  }
  .share-btn:active {
    transform: scale(0.98);
  }
  .share {
    position: absolute;
    inset: 0;
    z-index: 20;
    display: grid;
    grid-template-columns: minmax(0, 1fr) 340px;
    grid-template-rows: minmax(0, 1fr);
    overflow: hidden;
    background: rgba(8, 8, 10, 0.9);
    backdrop-filter: blur(14px);
    animation: share-in 0.28s ease both;
  }
  @keyframes share-in {
    from {
      opacity: 0;
    }
    to {
      opacity: 1;
    }
  }
  .share-stage {
    display: flex;
    align-items: center;
    justify-content: center;
    min-width: 0;
    min-height: 0;
    padding: 40px;
    overflow: hidden;
  }
  .share-frame {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 100%;
    height: 100%;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
  }
  .share-frame img {
    display: block;
    width: auto;
    height: auto;
    max-width: 100%;
    max-height: 100%;
    object-fit: contain;
    border-radius: 2px;
    outline: 1px solid rgba(255, 255, 255, 0.08);
    transition: opacity 0.2s ease;
  }
  .share-frame.busy img {
    opacity: 0.35;
  }
  .share-rendering {
    position: absolute;
    font-size: 10px;
    letter-spacing: 0.2em;
    text-transform: uppercase;
    color: var(--faint);
  }
  .share-side {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-height: 0;
    padding: 72px 36px 36px;
    border-left: 1px solid var(--line-strong);
    background: rgba(14, 14, 16, 0.6);
    overflow-y: auto;
  }
  .share-close {
    position: absolute;
    top: 24px;
    right: 24px;
    cursor: pointer;
  }
  .share-eyebrow {
    margin: 0;
    color: var(--accent);
    font-size: 10px;
    letter-spacing: 0.24em;
    text-transform: uppercase;
  }
  .share-heading {
    margin: 0;
    font-size: 30px;
    line-height: 1.02;
    letter-spacing: -0.02em;
  }
  .share-copy {
    margin: 0 0 8px;
    color: var(--dim);
    font-size: 13px;
    line-height: 1.55;
  }
  .share-formats {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .format {
    display: grid;
    grid-template-columns: 36px minmax(0, 1fr) auto;
    align-items: center;
    gap: 12px;
    padding: 12px 14px;
    background: transparent;
    border: 1px solid var(--line);
    border-radius: var(--radius-md);
    color: var(--text);
    text-align: left;
    cursor: pointer;
    transition:
      border-color 0.18s ease,
      background 0.18s ease;
  }
  .format:hover {
    border-color: var(--line-strong);
    background: var(--surface);
  }
  .format.active {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 8%, transparent);
  }
  .format-shape {
    position: relative;
    display: grid;
    place-items: center;
    justify-self: center;
    color: var(--dim);
    border: 1px solid currentColor;
    border-radius: 2px;
  }
  .format.active .format-shape {
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 12%, transparent);
  }
  .format-shape.sleeve {
    width: 24px;
    height: 24px;
  }
  .format-shape.sleeve::after {
    content: "";
    width: 11px;
    height: 11px;
    border: 1px solid currentColor;
    border-radius: 50%;
  }
  .format-shape.ticket {
    width: 28px;
    height: 18px;
    border-radius: 3px;
  }
  .format-shape.ticket::after {
    content: "";
    position: absolute;
    top: 2px;
    bottom: 2px;
    left: 9px;
    border-left: 1px dashed currentColor;
  }
  .format-shape.type {
    width: 24px;
    height: 24px;
    border: none;
    font-family: var(--font-serif);
    font-size: 19px;
    line-height: 1;
  }
  .format-shape.cover {
    width: 20px;
    height: 26px;
  }
  .format-shape.cover::after {
    content: "";
    position: absolute;
    inset: 0;
    background: currentColor;
    clip-path: polygon(0 0, 100% 0, 0 100%);
    opacity: 0.5;
  }
  .format-shape.index {
    width: 20px;
    height: 26px;
  }
  .format-shape.index::after {
    content: "";
    position: absolute;
    inset: 3px;
    background: repeating-linear-gradient(to bottom, currentColor 0 1px, transparent 1px 4px);
    opacity: 0.55;
  }
  .format-label {
    font-size: 13px;
  }
  .format-note {
    font-size: 10px;
    letter-spacing: 0.06em;
    color: var(--faint);
  }
  .share-save {
    margin-top: auto;
    padding: 15px 18px;
    background: var(--accent);
    color: #0e0e10;
    border: none;
    border-radius: var(--radius-md);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.16em;
    text-transform: uppercase;
    cursor: pointer;
    transition:
      filter 0.2s ease,
      transform 0.15s ease;
  }
  .share-save:hover {
    filter: brightness(1.1);
  }
  .share-save:active {
    transform: scale(0.99);
  }
  .share-save:disabled {
    opacity: 0.55;
    cursor: default;
  }
  @media (max-width: 860px) {
    .share {
      grid-template-columns: 1fr;
      grid-template-rows: minmax(0, 1fr) auto;
    }
    .share-stage {
      padding: 60px 20px 20px;
    }
    .share-side {
      gap: 10px;
      padding: 18px 20px 20px;
      border-left: none;
      border-top: 1px solid var(--line-strong);
    }
    .share-eyebrow,
    .share-heading,
    .share-copy {
      display: none;
    }
    .share-formats {
      display: grid;
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }
    .format {
      flex: 1;
      grid-template-columns: 1fr;
      justify-items: center;
      gap: 6px;
      padding: 10px;
    }
    .format-note {
      display: none;
    }
    .share-close {
      top: 16px;
      right: 16px;
    }
    .share-save {
      margin-top: 0;
    }
  }
  .dots {
    position: absolute;
    right: 20px;
    top: 50%;
    transform: translateY(-50%);
    z-index: 5;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
  }
  .dot {
    width: 3px;
    height: 3px;
    border-radius: 999px;
    border: none;
    padding: 0;
    background: rgba(255, 255, 255, 0.2);
    cursor: pointer;
    transition:
      height 0.25s ease,
      background 0.25s ease;
  }
  .dot:hover {
    background: rgba(255, 255, 255, 0.5);
  }
  .dot.active {
    height: 14px;
    background: var(--accent);
  }
  @media (max-width: 760px) {
    .feature,
    .feature.flip {
      flex-direction: column;
      align-items: flex-start;
    }
    .feature-art {
      width: min(100%, 340px);
      min-width: 0;
    }
    .time-grid {
      grid-template-columns: 1fr;
      gap: 0;
    }
    .dots {
      right: 10px;
    }
    .mega-line {
      font-size: clamp(72px, 20vw, 160px);
    }
  }
</style>
