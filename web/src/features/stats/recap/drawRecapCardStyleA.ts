import { t } from "@lib/i18n";
import type { CardStyle, DrawCtx } from "./recapCardTypes";

export function drawRecapCardStyleA(style: CardStyle, d: DrawCtx): void {
  const {
    g,
    w,
    h,
    u,
    pad,
    ink,
    muted,
    accent,
    onAccent,
    paper,
        serif,
    mono,
    year,
    peak,
    minutes,
    plays,
        rows,
    topArtist,
    topTrack,
    vibe,
        disc,
    sleeve,
    yearBlock,
    leaderRows,
    footer,
    fit,
    sign,
  } = d;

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
    g.fillText(fit(topArtist?.name ?? "ΓÇö", w - pad * 2), pad, Math.round(h * 0.525));

    g.fillStyle = muted;
    g.font = `500 ${Math.round(u * 0.017)}px ${mono}`;
    g.fillText(t("stats.topTrack").toUpperCase(), pad, Math.round(h * 0.6));
    g.fillStyle = ink;
    g.font = `italic 500 ${Math.round(u * 0.036)}px ${serif}`;
    g.fillText(fit(topTrack?.title ?? "ΓÇö", w - pad * 2), pad, Math.round(h * 0.65));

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
    const vibeText = `${vibe.label.toUpperCase()} Γîü ${t("stats.peakLabel")} ${peak}`;
    g.fillText(vibeText, pad + 16, h - pad);
    const room = w - pad * 2 - g.measureText(vibeText).width - 64;
    sign(w - pad, h - pad, room, ink, Math.round(u * 0.02));
  }
}
