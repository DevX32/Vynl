import { t, getLocale } from "@lib/i18n";
import { vynl } from "@lib/api/vynl";
import { convertFileSrc } from "@tauri-apps/api/core";
import { drawRecapCardStyleA } from "./drawRecapCardStyleA";
import { drawRecapCardStyleB } from "./drawRecapCardStyleB";
import {
  CARD_H,
  CARD_W,
  type CardStyle,
  type DrawCtx,
  type RecapCardContext,
} from "./recapCardTypes";

export {
  CARD_H,
  CARD_W,
  cardStyles,
  type CardStyle,
  type RecapCardContext,
} from "./recapCardTypes";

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

export async function renderRecapCard(
  style: CardStyle,
  ctx: RecapCardContext,
): Promise<Blob | null> {
  const { summary, topArtist, topTrack, topAlbum, signature } = ctx;
  const vibe = { label: ctx.vibeLabel };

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
      while (out.length > 1 && g.measureText(`${out}ΓÇª`).width > maxW) out = out.slice(0, -1);
      return `${out.trimEnd()}ΓÇª`;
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
        for (let dx = x + lw + labelSize; dx < x + width - vw - labelSize; dx += labelSize * 0.62) {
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
      const vibeText = `${vibe.label.toUpperCase()} Γîü ${t("stats.peakLabel")} ${peak}`;
      g.fillText(vibeText, pad + 16, h - pad);
      const room = w - pad * 2 - g.measureText(vibeText).width - 64;
      sign(w - pad, h - pad, room, ink, Math.round(u * 0.02));
    };

    const rows: [string, string][] = [
      [t("stats.topArtist"), topArtist?.name ?? "ΓÇö"],
      [t("stats.topTrack"), topTrack?.title ?? "ΓÇö"],
      [t("stats.plays"), plays],
      [t("stats.minutesLabel"), minutes],
    ];

    const d: DrawCtx = {
      g,
      w,
      h,
      u,
      pad,
      inset,
      ink,
      muted,
      accent,
      onAccent,
      paper,
      surface,
      serif,
      mono,
      year,
      peak,
      minutes,
      plays,
      img,
      rows,
      topArtist,
      topTrack,
      vibe,
      summary,
      signature,
      headerY,
      disc,
      sleeve,
      yearBlock,
      leaderRows,
      footer,
      fit,
      sign,
    };
    if (style === "sleeve" || style === "ticket" || style === "type") {
      drawRecapCardStyleA(style, d);
    } else {
      drawRecapCardStyleB(style, d);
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
