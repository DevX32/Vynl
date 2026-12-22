import { t } from "@lib/i18n";
import type { CardStyle, DrawCtx } from "./recapCardTypes";

export function drawRecapCardStyleB(style: CardStyle, d: DrawCtx): void {
  const {
    g,
    w,
    h,
    u,
    pad,
    ink,
    muted,
    accent,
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
    headerY,
    disc,
    sleeve,
    yearBlock,
            fit,
    sign,
  } = d;

  if (style === "cover") {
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
    g.fillText(fit(topArtist?.name ?? "ΓÇö", colX - pad - 24), pad, photoH + Math.round(u * 0.092));
    g.font = `italic 500 ${Math.round(u * 0.026)}px ${serif}`;
    g.fillText(fit(topTrack?.title ?? "ΓÇö", colX - pad - 24), pad, photoH + Math.round(u * 0.185));

    g.font = `500 ${Math.round(u * 0.042)}px ${serif}`;
    g.textAlign = "right";
    g.fillText(plays, w - pad, photoH + Math.round(u * 0.092));
    g.fillText(minutes, w - pad, photoH + Math.round(u * 0.185));
    g.textAlign = "left";

    g.fillStyle = accent;
    g.fillRect(pad, h - pad - 7, 7, 7);
    g.fillStyle = muted;
    g.font = `500 ${Math.round(u * 0.015)}px ${mono}`;
    const vibeText = `${vibe.label.toUpperCase()} Γîü ${t("stats.peakLabel")} ${peak}`;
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
      `${vibe.label.toUpperCase()} Γîü ${t("stats.peakLabel")} ${peak}`,
      pad + 16,
      h - pad,
    );
    g.textAlign = "right";
    g.fillText("01 / 01", w - pad, h - pad);
    g.textAlign = "left";
  }
}
