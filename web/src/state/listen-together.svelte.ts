import { toasts } from "@lib/ui/notch";
import { t } from "@lib/i18n";

export const JAM_ALPHABET = "ABCDEFGHJKMNPQRSTUVWXYZ23456789";
export const JAM_CODE_LEN = 6;

export interface JamMember {
  id: string;
  name: string;
}
export interface JamQueueItem {
  id: string;
  title: string;
  artist: string;
  duration: number | null;
  cover?: string | null;
}
export interface JamState {
  queue: JamQueueItem[];
  index: number;
  id: string;
  pos: number;
  playing: boolean;
  ts?: number;
}
export interface JamTick {
  id: string;
  pos: number;
  playing: boolean;
  ts?: number;
}

type JamEvent =
  | {
      type: "welcome";
      you: string;
      host: string;
      control: boolean;
      members: JamMember[];
      state: JamState | null;
      tick: JamTick | null;
      now: number;
    }
  | { type: "members"; host: string; members: JamMember[] }
  | { type: "control"; on: boolean }
  | { type: "state"; state: JamState; ts: number }
  | { type: "tick"; tick: JamTick; ts: number }
  | { type: "req"; from: string; name: string; cmd: any }
  | { type: "notice"; text: string }
  | { type: "closed"; text: string }
  | { type: "reconnecting" };

let _ws: WebSocket | null = null;
let _code = $state("");
let _you = $state("");
let _host = $state("");
let _members = $state<JamMember[]>([]);
let _control = $state(false);
let _connected = $state(false);
let _connecting = $state(false);
let _error = $state<string | null>(null);
let _offset = 0;
let _lastPlaying: boolean | null = null;
let _bestRtt = Number.MAX_SAFE_INTEGER;
let _pingsLeft = 0;
let _pingTimer: number | null = null;
let _keepaliveTimer: number | null = null;
let _manualClose = false;
let _retries = 0;
let _lastStart = 0;

const listeners = new Set<(e: JamEvent) => void>();

export function onJamEvent(fn: (e: JamEvent) => void): () => void {
  listeners.add(fn);
  return () => listeners.delete(fn);
}
function emit(e: JamEvent): void {
  for (const fn of listeners) fn(e);
}

export function getJamCode(): string {
  return _code;
}
export function getJamYou(): string {
  return _you;
}
export function getJamHost(): string {
  return _host;
}
export function getJamMembers(): readonly JamMember[] {
  return _members;
}
export function isJamHost(): boolean {
  return !!_you && _you === _host;
}
export function isJamConnected(): boolean {
  return _connected;
}
export function isJamConnecting(): boolean {
  return _connecting;
}
export function getJamError(): string | null {
  return _error;
}
export function getJamControl(): boolean {
  return _control;
}

export function getJamPlaying(): boolean | null {
  return _lastPlaying;
}

export function normalizeJamCode(code: string): string | null {
  const c = code.replace(/[\s-]/g, "").toUpperCase();
  const key = c.length === JAM_CODE_LEN + 2 && c.startsWith("JM") ? c.slice(2) : c;
  return key.length === JAM_CODE_LEN && [...key].every((ch) => JAM_ALPHABET.includes(ch))
    ? key
    : null;
}

export function newJamCode(): string {
  let out = "";
  const bytes = new Uint32Array(JAM_CODE_LEN);
  crypto.getRandomValues(bytes);
  for (let i = 0; i < JAM_CODE_LEN; i++) out += JAM_ALPHABET[bytes[i] % JAM_ALPHABET.length];
  return out;
}

const RELAY = "wss://vynl-listen.devx32.workers.dev";

function relayBase(): string {
  const raw = (import.meta.env.VITE_LISTEN_RELAY as string | undefined) || RELAY;
  return raw.replace(/\/$/, "");
}

function clearTimers(): void {
  if (_pingTimer) {
    window.clearInterval(_pingTimer);
    _pingTimer = null;
  }
  if (_keepaliveTimer) {
    window.clearInterval(_keepaliveTimer);
    _keepaliveTimer = null;
  }
}

function resetRoom(): void {
  _you = "";
  _host = "";
  _members = [];
  _control = false;
  _connected = false;
  _lastPlaying = null;
}

function closeSocket(sendBye: boolean): void {
  clearTimers();
  const ws = _ws;
  _ws = null;
  if (!ws) return;
  try {
    if (sendBye && ws.readyState === WebSocket.OPEN) ws.send(JSON.stringify({ t: "bye" }));
  } catch {}
  try {
    ws.close();
  } catch {}
}

export function leaveJam(): void {
  _manualClose = true;
  _connecting = false;
  _error = null;
  const code = _code;
  closeSocket(true);
  resetRoom();
  _code = "";
  if (code) emit({ type: "closed", text: "" });
}

function serverNow(): number {
  return Date.now() + _offset;
}

function send(msg: unknown): void {
  if (_ws?.readyState === WebSocket.OPEN) _ws.send(JSON.stringify(msg));
}

export function jamNow(): number {
  return serverNow();
}

export function sendJamState(state: JamState): void {
  if (isJamHost()) {
    send({
      t: "state",
      vid: state.id,
      queue: state.queue,
      index: state.index,
      pos: state.pos,
      playing: state.playing,
    });
  }
}
export function sendJamTick(tick: JamTick): void {
  if (isJamHost()) send({ t: "tick", vid: tick.id, pos: tick.pos, playing: tick.playing });
}
export function sendJamControl(on: boolean): void {
  if (isJamHost()) send({ t: "control", on });
}
export function sendJamRequest(cmd: unknown): void {
  send({ t: "req", cmd });
}

export function sendJamNotice(text: string): void {
  if (isJamHost()) send({ t: "notice", text });
}

export function isJamSocketOpen(): boolean {
  return _ws?.readyState === WebSocket.OPEN;
}

export function isJamGuestControl(): boolean {
  return _connected && !isJamHost() && _control && isJamSocketOpen();
}

export function jamGuestRequest(cmd: unknown): boolean {
  if (!isJamGuestControl()) return false;
  sendJamRequest(cmd);
  return true;
}
export function endJam(): void {
  if (isJamHost()) send({ t: "end" });
}

function connect(code: string, create: boolean, name: string): void {
  _manualClose = false;
  _connecting = true;
  _error = null;
  _code = code;
  _lastStart = Date.now();
  const url = `${relayBase()}/jam/${encodeURIComponent(code)}?create=${create ? "1" : "0"}&name=${encodeURIComponent(name || "Guest")}&v=1`;
  const ws = new WebSocket(url);
  _ws = ws;

  ws.onopen = () => {
    _retries = 0;
    _bestRtt = Number.MAX_SAFE_INTEGER;
    _pingsLeft = 5;
    clearTimers();
    _keepaliveTimer = window.setInterval(() => {
      if (_ws?.readyState === WebSocket.OPEN) _ws.send("ping");
    }, 25000);
    _pingTimer = window.setInterval(() => {
      if (_pingsLeft <= 0) {
        if (_pingTimer) {
          window.clearInterval(_pingTimer);
          _pingTimer = null;
        }
        return;
      }
      _pingsLeft--;
      send({ t: "ping", c: Date.now() });
    }, 200);
  };

  ws.onmessage = (ev) => {
    if (typeof ev.data !== "string") return;
    if (ev.data === "pong") return;
    let msg: any;
    try {
      msg = JSON.parse(ev.data);
    } catch {
      return;
    }
    switch (msg.t) {
      case "welcome": {
        _you = msg.you;
        _host = msg.host;
        _control = !!msg.control;
        _members = msg.members ?? [];
        _connected = true;
        _connecting = false;
        _error = null;
        _offset = (msg.now ?? Date.now()) - Date.now();
        const state = msg.state
          ? {
              queue: msg.state.queue ?? [],
              index: msg.state.index ?? 0,
              id: msg.state.vid ?? msg.state.id ?? "",
              pos: msg.state.pos ?? 0,
              playing: !!msg.state.playing,
              ts: typeof msg.state.ts === "number" ? msg.state.ts : undefined,
            }
          : null;
        const tick = msg.tick
          ? {
              id: msg.tick.vid ?? msg.tick.id ?? "",
              pos: msg.tick.pos ?? 0,
              playing: !!msg.tick.playing,
              ts: typeof msg.tick.ts === "number" ? msg.tick.ts : undefined,
            }
          : null;
        _lastPlaying = state?.playing ?? tick?.playing ?? null;
        emit({
          type: "welcome",
          you: _you,
          host: _host,
          control: _control,
          members: _members,
          state,
          tick,
          now: msg.now ?? Date.now(),
        });
        break;
      }
      case "members":
        _host = msg.host;
        _members = msg.members ?? [];
        emit({ type: "members", host: _host, members: _members });
        break;
      case "control":
        _control = !!msg.on;
        emit({ type: "control", on: _control });
        break;
      case "state":
        _lastPlaying = !!msg.playing;
        emit({
          type: "state",
          state: {
            queue: msg.queue ?? [],
            index: msg.index ?? 0,
            id: msg.vid ?? msg.id ?? "",
            pos: msg.pos ?? 0,
            playing: !!msg.playing,
          },
          ts: msg.ts ?? serverNow(),
        });
        break;
      case "tick":
        _lastPlaying = !!msg.playing;
        emit({
          type: "tick",
          tick: {
            id: msg.vid ?? msg.id ?? "",
            pos: msg.pos ?? 0,
            playing: !!msg.playing,
          },
          ts: msg.ts ?? serverNow(),
        });
        break;
      case "req":
        emit({ type: "req", from: msg.from, name: msg.name, cmd: msg.cmd });
        break;
      case "notice":
        emit({ type: "notice", text: msg.text ?? "" });
        toasts.warning(msg.text ?? "");
        break;
      case "pong": {
        const rtt = Date.now() - (msg.c ?? Date.now());
        if (rtt >= 0 && rtt < _bestRtt) {
          _bestRtt = rtt;
          _offset = (msg.s ?? Date.now()) - ((msg.c ?? Date.now()) + Math.floor(rtt / 2));
        }
        break;
      }
      case "error": {
        const text = msg.msg || msg.code || "Connection error";
        if (msg.code === "not_found" || msg.code === "taken" || msg.code === "full") {
          const keys: Record<string, string> = {
            not_found: "listenAlong.roomNotFound",
            taken: "listenAlong.roomTaken",
            full: "listenAlong.roomFull",
          };
          _manualClose = true;
          _connecting = false;
          resetRoom();
          _error = null;
          const msgText = t(keys[msg.code] ?? "listenAlong.roomEnded");
          toasts.error(msgText);
          emit({ type: "closed", text: msgText });
        } else if (msg.code === "bad") {
          emit({ type: "notice", text });
          toasts.warning(text);
        } else if (msg.code === "denied" || msg.code === "rate") {
          emit({ type: "notice", text });
          toasts.warning(
            msg.code === "rate" ? t("listenAlong.slowDown") : t("listenAlong.hostOnly"),
          );
        } else {
          _error = null;
          _connecting = false;
          toasts.error(text);
          emit({ type: "closed", text });
        }
        break;
      }
      case "ended":
        leaveJam();
        toasts.info(t("listenAlong.roomEnded"));
        emit({ type: "closed", text: t("listenAlong.roomEnded") });
        break;
    }
  };

  ws.onclose = () => {
    clearTimers();
    if (_ws === ws) _ws = null;
    const wasConnected = _connected;
    if (_manualClose) {
      _connecting = false;
      resetRoom();
      return;
    }
    if (!wasConnected) {
      _connecting = false;
      resetRoom();
      const text = _error || "Could not connect to relay";
      _error = null;
      toasts.error(text);
      emit({ type: "closed", text });
      return;
    }
    if (Date.now() - _lastStart > 120000) _retries = 0;
    _retries++;
    if (_retries > 6) {
      _connecting = false;
      resetRoom();
      _error = null;
      toasts.error("Connection lost");
      emit({ type: "closed", text: "Connection lost" });
      return;
    }
    emit({ type: "reconnecting" });
    _connecting = true;
    window.setTimeout(() => {
      if (!_manualClose && _code) connect(_code, false, name);
    }, 2000 * _retries);
  };

  ws.onerror = () => {};
}

export function createJam(name: string): string {
  if (_connecting || _connected) return _code;
  const code = newJamCode();
  connect(code, true, name);
  return code;
}

export function joinJam(code: string, name: string): boolean {
  if (_connecting || _connected) return true;
  const normalized = normalizeJamCode(code);
  if (!normalized) {
    _error = null;
    toasts.error("Invalid room code");
    return false;
  }
  connect(normalized, false, name);
  return true;
}

export function jamLocalInstant(ts: number): number {
  const age = Math.max(0, Math.min(60000, serverNow() - ts));
  return Date.now() - age;
}
