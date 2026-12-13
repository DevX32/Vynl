import type { LyricsResult } from "@lib/api/types";

export type Word = {
  time: number;
  text: string;
  end?: number;
  bg?: boolean;
  sep?: boolean;
};

export type LyricLine = {
  time: number;
  text: string;
  words?: Word[];
  end?: number;
  bg?: boolean;
  agent?: string;
  roman?: string;
  translation?: string;
};

const NOMINAL_LINE_SECS = 4;
const MIN_WORD_SECS = 0.12;

const STAMP_RE = /\[[ \t]*(\d{1,3}):(\d{1,2})(?::(\d{1,4}))?(?:[.,](\d{1,4}))?[ \t]*\]/g;
export const HAS_STAMP_RE = /\[[ \t]*\d{1,3}:\d{1,2}(?::\d{1,4})?(?:[.,]\d{1,4})?[ \t]*\]/;
const WORD_TAG_RE = /<[ \t]*(\d{1,3}):(\d{1,2})(?::(\d{1,4}))?(?:[.,](\d{1,4}))?[ \t]*>/g;
const WORD_TAG_STRIP_RE = /<[ \t]*\d{1,3}:\d{1,2}(?::\d{1,4})?(?:[.,]\d{1,4})?[ \t]*>/g;
const METADATA_TAG_RE =
  /^\[(ar|ti|al|au|by|offset|re|ve|length|created|tool|version|application):/i;
const OFFSET_TAG_RE = /^\[offset:\s*([+-]?\d+)\s*\]/i;
const TITLE_TAG_RE = /^\[ti:\s*(.*?)\s*\]/i;
const ARTIST_TAG_RE = /^\[ar:\s*(.*?)\s*\]/i;
const CREDIT_LINE_RE =
  /^(?:composed|written|lyrics?|produced|arranged|music|performed|sung|vocals?|rap|mixed|mastered|engineered|recorded|programmed|published|translated|romanized|transcribed|courtesy|source)\b\s*(?:by|:)|^(?:作词|作詞|作曲|编曲|編曲|制作人|製作人|演唱|翻译|翻譯|词|詞|曲)\s*[:：]/i;
const CREDIT_SYMBOL_RE = /^[℗©(]/;

function isCreditLine(text: string): boolean {
  const t = text.trim();
  if (!t) return false;
  return (
    CREDIT_LINE_RE.test(t) ||
    (CREDIT_SYMBOL_RE.test(t) && /\b(?:by|records|music|copyright|rights)\b/i.test(t))
  );
}

function clockSeconds(m: RegExpExecArray): number {
  const a = Number(m[1]);
  const b = Number(m[2]);
  const third = m[3];
  const frac = m[4] ? Number(`0.${m[4]}`) : 0;
  if (!third) return a * 60 + b + frac;
  return a * 3600 + b * 60 + Number(third) + frac;
}

function readOffsetSecs(text: string): number {
  for (const raw of text.split(/\r?\n/)) {
    const m = OFFSET_TAG_RE.exec(raw.trim());
    if (m) {
      const ms = Number(m[1]);
      if (Number.isFinite(ms)) return ms / 1000;
    }
  }
  return 0;
}

function readLrcMeta(text: string): { title: string; artist: string } {
  let title = "";
  let artist = "";
  for (const raw of text.split(/\r?\n/)) {
    const line = raw.trim();
    if (!title) {
      const m = TITLE_TAG_RE.exec(line);
      if (m) title = m[1].trim();
    }
    if (!artist) {
      const m = ARTIST_TAG_RE.exec(line);
      if (m) artist = m[1].trim();
    }
    if (title && artist) break;
  }
  return { title, artist };
}

function isHeaderLine(text: string, meta: { title: string; artist: string }): boolean {
  const t = text.trim().toLowerCase();
  if (!t) return false;
  const title = meta.title.trim().toLowerCase();
  const artist = meta.artist.trim().toLowerCase();
  if (title && artist) {
    if (t === `${title} - ${artist}` || t === `${artist} - ${title}`) return true;
    if (t === `${title} — ${artist}` || t === `${artist} — ${title}`) return true;
  }
  if (title && t === title) return true;
  return false;
}

function cleanLineText(text: string): string {
  return text.replace(WORD_TAG_STRIP_RE, "").replace(/\s+/g, " ").trim();
}

export function plainLine(line: string): string {
  return cleanLineText(line.replace(STAMP_RE, ""));
}

function parseEnhancedWords(body: string, offset = 0, lineStart = 0): Word[] | null {
  const stamps: number[] = [];
  WORD_TAG_RE.lastIndex = 0;
  let wm: RegExpExecArray | null;
  while ((wm = WORD_TAG_RE.exec(body))) stamps.push(clockSeconds(wm) + offset);
  if (stamps.length === 0) return null;

  const segments = body.split(WORD_TAG_STRIP_RE);
  const words: Word[] = [];
  const prefix = (segments[0] ?? "").trim();
  if (prefix) words.push({ time: lineStart, text: prefix, sep: false });

  for (let i = 0; i < stamps.length; i++) {
    const seg = segments[i + 1] ?? "";
    const text = seg.trim();
    if (!text) continue;
    const lead = seg.length - seg.trimStart().length;
    const trail = seg.length - seg.trimEnd().length;
    if (lead > 0 && words.length > 0) {
      words[words.length - 1] = { ...words[words.length - 1], sep: true };
    }
    words.push({ time: stamps[i], text, sep: trail > 0 });
  }
  return words.length > 0 ? words : null;
}

function distributeWords(text: string, start: number, end: number): Word[] {
  const parts = text.split(/\s+/).filter(Boolean);
  if (parts.length === 0) return [];
  const slice = Math.max(end - start, MIN_WORD_SECS * parts.length) / parts.length;
  return parts.map((text, i) => ({
    time: start + i * slice,
    text,
    end: start + (i + 1) * slice,
  }));
}

function isChronological(lyricLines: LyricLine[]): boolean {
  let last = -Infinity;
  for (const line of lyricLines) {
    if (line.time < 0) continue;
    if (line.time < last) return false;
    last = line.time;
  }
  return true;
}

function applyEstimatedWords(lyricLines: LyricLine[]): LyricLine[] {
  return lyricLines.map((line, i) => {
    if (line.time < 0 || line.words?.length || isInstrumental(line.text)) return line;
    const next = lyricLines.slice(i + 1).find((candidate) => candidate.time > line.time);
    const end = next ? next.time : line.time + NOMINAL_LINE_SECS;
    const words = distributeWords(line.text, line.time, end);
    return words.length > 0 ? { ...line, end, words } : line;
  });
}

function finalizeLrcLines(lyricLines: LyricLine[]): LyricLine[] {
  if (isChronological(lyricLines)) return applyEstimatedWords(lyricLines);
  const timed = lyricLines.filter((l) => l.time >= 0).sort((a, b) => a.time - b.time);
  const untimed = lyricLines.filter((l) => l.time < 0);
  return applyEstimatedWords([...timed, ...untimed]);
}

function parseLrc(text: string): LyricLine[] {
  const out: LyricLine[] = [];
  const offset = readOffsetSecs(text);
  const meta = readLrcMeta(text);

  for (const raw of text.split(/\r?\n/)) {
    if (METADATA_TAG_RE.test(raw.trim())) continue;

    const stamps: number[] = [];
    STAMP_RE.lastIndex = 0;
    let m: RegExpExecArray | null;
    while ((m = STAMP_RE.exec(raw))) stamps.push(clockSeconds(m) + offset);
    const body = raw.replace(STAMP_RE, "").replace(/\s+/g, " ").trim();

    if (stamps.length === 0) {
      const plain = cleanLineText(body);
      if (plain && !isCreditLine(plain)) out.push({ time: -1, text: plain });
      continue;
    }

    const words = parseEnhancedWords(body, offset, stamps[0]) ?? undefined;
    const cleanBody = cleanLineText(body);
    if (isCreditLine(cleanBody)) continue;
    for (const time of stamps) out.push({ time, text: cleanBody, words });
  }

  const filtered = out.filter(
    (line, i) => !(i < 3 && line.time >= 0 && line.time < 10 && isHeaderLine(line.text, meta)),
  );
  return finalizeLrcLines(filtered);
}

function parseClock(value: string): number {
  const v = value.trim();
  const m = /^(?:(\d+):)?(\d{1,2}):(\d{1,2})(?:[.:](\d{1,3}))?$/.exec(v);
  if (m) {
    const hours = m[1] ? Number(m[1]) : 0;
    const frac = m[4] ? Number(`0.${m[4]}`) : 0;
    return hours * 3600 + Number(m[2]) * 60 + Number(m[3]) + frac;
  }
  const secs = Number(v.replace(/s$/i, ""));
  return Number.isFinite(secs) ? secs : 0;
}

function parseTtmlTime(value: string, offset: number, tickRate: number, frameRate: number): number {
  const v = value.trim();
  const tick = /^([+-]?\d+(?:\.\d+)?)t$/.exec(v);
  if (tick) {
    const rate = tickRate > 0 ? tickRate : frameRate > 0 ? frameRate : 1;
    return Number(tick[1]) / rate + offset;
  }
  const m = /^(?:(\d+):)?(\d{1,2}):(\d{1,2})(?:([.:])(\d{1,3}))?$/.exec(v);
  if (m) {
    let frac = 0;
    if (m[5]) {
      frac = m[4] === ":" && frameRate > 0 ? Number(m[5]) / frameRate : Number(`0.${m[5]}`);
    }
    return Number(m[1] ?? 0) * 3600 + Number(m[2]) * 60 + Number(m[3]) + frac + offset;
  }
  const secs = Number(v.replace(/s$/i, ""));
  return (Number.isFinite(secs) ? secs : 0) + offset;
}

function parseOffsetAttr(attr: string): number {
  const clock = /offset\s*=\s*"([^"]+)"/i.exec(attr);
  if (clock) {
    const raw = clock[1].trim();
    const sign = raw.startsWith("-") ? -1 : 1;
    return sign * parseClock(raw.replace(/^[+-]/, ""));
  }
  const secs = /=\s*"?([\d.]+)"?\s*s"?$/i.exec(attr);
  return secs ? Number(secs[1]) : 0;
}

function decodeEntities(s: string): string {
  return s
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">")
    .replace(/&quot;/g, '"')
    .replace(/&apos;/g, "'")
    .replace(/&#(\d+);/g, (_, d: string) => String.fromCharCode(Number(d)))
    .replace(/&#x([0-9a-f]+);/gi, (_, h: string) => String.fromCharCode(parseInt(h, 16)))
    .replace(/&amp;/g, "&");
}

type RawSpan = {
  time: number | null;
  text: string;
  end: number | null;
  bg: boolean;
  sep: boolean;
  roman: boolean;
  trans: boolean;
};

const ROMAN_SPAN_RE = /roman|romaji|translit/i;
const TRANS_SPAN_RE = /translat/i;
const BG_ROLE_RE = /(^|[-_])bg$|background/;

function collectSpans(
  node: Node,
  out: RawSpan[],
  sep: boolean,
  bg: boolean,
  parseTime: (value: string) => number,
  attr: (el: Element, name: string) => string | null,
): boolean {
  let separated = sep;
  for (const child of Array.from(node.childNodes)) {
    if (child.nodeType === 3) {
      const raw = child.textContent ?? "";
      if (!raw) continue;
      const text = raw.replace(/\s+/g, " ").trim();
      if (text) {
        out.push({
          time: null,
          text,
          end: null,
          bg,
          sep: separated || /^\s/.test(raw),
          roman: false,
          trans: false,
        });
      }
      separated = /\s$/.test(raw);
      continue;
    }

    const el = child as Element;
    if (el.nodeName === "br") {
      separated = true;
      continue;
    }

    const role = (attr(el, "ttm:role") ?? attr(el, "role") ?? "").toLowerCase();
    const childBg = bg || BG_ROLE_RE.test(role);
    const beginRaw = attr(el, "begin");

    if (el.nodeName === "span" && beginRaw !== null) {
      const raw = decodeEntities(el.textContent ?? "").replace(/\s+/g, " ");
      const text = raw.trim();
      if (!text) {
        separated = false;
        continue;
      }
      const time = parseTime(beginRaw);
      const endRaw = attr(el, "end");
      const endNum = endRaw !== null ? parseTime(endRaw) : null;
      const isTrans = TRANS_SPAN_RE.test(role);
      out.push({
        time,
        text,
        end: endNum !== null && endNum > time ? endNum : null,
        bg: childBg,
        sep: separated || /^\s/.test(raw),
        roman: !isTrans && ROMAN_SPAN_RE.test(role),
        trans: isTrans,
      });
      separated = /\s$/.test(raw);
      continue;
    }

    separated = collectSpans(el, out, separated, childBg, parseTime, attr);
  }
  return separated;
}

function parseTtml(text: string): LyricLine[] {
  const doc = new DOMParser().parseFromString(text, "application/xml");
  if (doc.querySelector("parsererror")) return [];

  const body = doc.querySelector("body");
  if (!body) return [];

  let offset = 0;
  let frameRate = 0;
  let tickRate = 0;
  const ittp = doc.querySelector("head > ittp, head > metadata > ittp");
  if (ittp) {
    const frame = Number(ittp.getAttribute("ttp:frameRate"));
    const tick = Number(ittp.getAttribute("ttp:tickRate"));
    if (Number.isFinite(frame) && frame > 0) frameRate = frame;
    if (Number.isFinite(tick) && tick > 0) tickRate = tick;
  }

  const timing = body.getAttribute("itunes:timing");
  if (timing) offset += parseOffsetAttr(`offset="${timing}"`);

  const parseTime = (raw: string): number => parseTtmlTime(raw, offset, tickRate, frameRate);
  const attr = (el: Element, name: string): string | null =>
    el.getAttribute(name) ?? el.getAttributeNS("*", name.split(":")[1]);
  const roleOf = (el: Element): string => (attr(el, "ttm:role") ?? "").toLowerCase();

  const out: LyricLine[] = [];
  const romans: Array<{ time: number; text: string }> = [];
  const translines: Array<{ time: number; text: string }> = [];

  body.querySelectorAll("p").forEach((p) => {
    const beginRaw = attr(p, "begin");
    if (beginRaw === null) return;
    const start = parseTime(beginRaw);
    const endRaw = attr(p, "end");
    const endRawNum = endRaw !== null ? parseTime(endRaw) : null;
    const end = endRawNum !== null && endRawNum > start ? endRawNum : null;
    const role = roleOf(p);
    const isTranslationRole = /translation/.test(role);
    const isRomanRole = /romanization|romaji|translit|roman/.test(role) && !isTranslationRole;

    const spans: RawSpan[] = [];
    collectSpans(p, spans, false, false, parseTime, attr);
    const usable = spans.filter((s) => !s.roman && !s.trans);
    const inlineRoman = spans
      .filter((s) => s.roman)
      .map((s) => s.text)
      .join(" ")
      .replace(/\s+/g, " ")
      .trim();
    const inlineTrans = spans
      .filter((s) => s.trans)
      .map((s) => s.text)
      .join(" ")
      .replace(/\s+/g, " ")
      .trim();

    const words: Word[] = [];
    for (const span of usable) {
      const last = words[words.length - 1];
      const time = span.time ?? (last ? (last.end ?? last.time) : start);
      if (span.bg) {
        words.push({
          time,
          text: span.text,
          ...(span.end !== null ? { end: span.end } : {}),
          bg: true,
        });
        continue;
      }
      if (last && !last.bg && !span.sep) {
        words[words.length - 1] = {
          ...last,
          text: last.text + span.text,
          ...(span.end !== null ? { end: span.end } : {}),
        };
        continue;
      }
      words.push({
        time,
        text: span.text,
        ...(span.end !== null ? { end: span.end } : {}),
      });
    }

    const lineText = words
      .map((w) => w.text)
      .join(" ")
      .replace(/\s+/g, " ")
      .trim();
    if (!lineText && !inlineTrans) return;
    if (isCreditLine(lineText || inlineTrans)) return;

    if (isTranslationRole) {
      translines.push({ time: start, text: inlineTrans || lineText });
      return;
    }
    if (isRomanRole) {
      romans.push({ time: start, text: lineText });
      return;
    }

    const wordTimed = spans.some((s) => s.time !== null);
    out.push({
      time: start,
      text: lineText,
      ...(wordTimed && words.length > 0 ? { words } : {}),
      ...(end !== null ? { end } : {}),
      ...(BG_ROLE_RE.test(role) ? { bg: true } : {}),
      ...(attr(p, "ttm:agent") ? { agent: attr(p, "ttm:agent")! } : {}),
      ...(inlineRoman ? { roman: inlineRoman } : {}),
      ...(inlineTrans ? { translation: inlineTrans } : {}),
    });
  });

  const agents: string[] = [];
  for (const line of out) {
    if (line.agent && !agents.includes(line.agent)) agents.push(line.agent);
  }
  if (agents.length < 2) {
    for (const line of out) delete line.agent;
  } else {
    const [first, second] = agents;
    for (const line of out) {
      if (line.agent === first) line.agent = "v1";
      else if (line.agent === second) line.agent = "v2";
      else delete line.agent;
    }
  }

  if (romans.length > 0) {
    for (const r of romans) {
      let best: LyricLine | null = null;
      let bestDist = Infinity;
      for (const line of out) {
        if (line.roman) continue;
        const d = Math.abs(line.time - r.time);
        if (d < bestDist) {
          bestDist = d;
          best = line;
        }
      }
      if (best && bestDist < 5) best.roman = r.text;
    }
  }
  if (translines.length > 0) {
    for (const tr of translines) {
      let best: LyricLine | null = null;
      let bestDist = Infinity;
      for (const line of out) {
        if (line.translation) continue;
        const d = Math.abs(line.time - tr.time);
        if (d < bestDist) {
          bestDist = d;
          best = line;
        }
      }
      if (best && bestDist < 5) best.translation = tr.text;
    }
  }

  return finalizeLrcLines(out);
}

function parsePlainText(text: string): LyricLine[] {
  const out: LyricLine[] = [];
  for (const raw of text.split(/\r?\n/)) {
    const line = plainLine(raw);
    if (line && !isCreditLine(line)) out.push({ time: -1, text: line });
  }
  return out;
}

function isTtmlText(text: string): boolean {
  return /<(?:ttml|tt)(?=[\s>/])/i.test(text);
}

export function lyricsKindOf(text: string): LyricsResult["kind"] {
  if (isTtmlText(text)) return "ttml";
  if (HAS_STAMP_RE.test(text)) return "lrc";
  return "txt";
}

function parseByKind(text: string, kind: LyricsResult["kind"]): LyricLine[] {
  if (kind === "ttml") return parseTtml(text);
  if (kind === "lrc") return parseLrc(text);
  return parsePlainText(text);
}

function mergeTranslation(lines: LyricLine[], translation: string): void {
  const kind = lyricsKindOf(translation);
  const tlines = parseByKind(translation, kind);
  if (tlines.length === 0) return;
  const timed = tlines.every((l) => l.time >= 0);
  if (timed && lines.some((l) => l.time >= 0)) {
    for (const tr of tlines) {
      if (!tr.text.trim()) continue;
      let best: LyricLine | null = null;
      let bestDist = Infinity;
      for (const line of lines) {
        if (line.translation || line.time < 0) continue;
        const d = Math.abs(line.time - tr.time);
        if (d < bestDist) {
          bestDist = d;
          best = line;
        }
      }
      if (best && bestDist < 5) best.translation = tr.text;
    }
    return;
  }
  const src = lines.filter((l) => l.text.trim() || isInstrumental(l.text));
  const tgt = tlines.filter((l) => l.text.trim());
  const n = Math.min(src.length, tgt.length);
  for (let i = 0; i < n; i++) {
    if (!src[i].translation && tgt[i].text) src[i].translation = tgt[i].text;
  }
}

export function toLyricLines(res: LyricsResult): LyricLine[] {
  const kind = res.kind === "txt" ? lyricsKindOf(res.text) : res.kind;
  const lines = parseByKind(res.text, kind);
  if (res.translation?.trim()) mergeTranslation(lines, res.translation);
  return lines;
}

const DECORATION_ONLY_RE = /^[\s\p{P}\p{S}]+$/u;
const WRAP_OPEN_RE = /^[\[({<【（\s♪♫♩♬*]*/u;
const WRAP_CLOSE_RE = /[\s:;,.·…~～\-–—_)\]}>\uff09】♪♫♩♬*]*$/u;
const INSTRUMENTAL_WORD_RE =
  /^(?:instrumental|inst\.?|interlude|intermission|outro|intro|solo|break|bridge|build[\s._-]?up|fade[\s._-]?(?:out|in)|prelude|postlude|reprise|silence|soundcheck|music)$/i;
const INSTRUMENTAL_PHRASE_RE =
  /^(?:(?:instrumental|inst\.?|music)[\s._-]+(?:break|solo|section|pass|part|interlude|intro|outro)|(?:guitar|piano|string|sax|synth|drum|flute|violin|cello|trumpet|organ)[\s._-]*solo|no\s+lyrics?|end\s+of\s+song)$/i;
const instrumentalCache = new Map<string, boolean>();

export function isInstrumental(text: string): boolean {
  const cached = instrumentalCache.get(text);
  if (cached !== undefined) return cached;
  const raw = text.trim();
  let value = false;
  if (!raw || DECORATION_ONLY_RE.test(raw)) value = true;
  else {
    const t = raw.replace(WRAP_OPEN_RE, "").replace(WRAP_CLOSE_RE, "").trim();
    value =
      !t ||
      DECORATION_ONLY_RE.test(t) ||
      INSTRUMENTAL_WORD_RE.test(t) ||
      INSTRUMENTAL_PHRASE_RE.test(t);
  }
  if (instrumentalCache.size >= 500) instrumentalCache.clear();
  instrumentalCache.set(text, value);
  return value;
}
