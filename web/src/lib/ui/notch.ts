import { writable } from "svelte/store";

type ToastKind = "info" | "success" | "error" | "warning";

interface ToastItem {
  id: number;
  message: string;
  kind: ToastKind;
  duration: number;
  seq: number;
}

const PRIORITY: Record<ToastKind, number> = {
  error: 3,
  warning: 2,
  success: 1,
  info: 0,
};

const DEFAULT_DURATION: Record<ToastKind, number> = {
  error: 6000,
  warning: 5000,
  success: 3000,
  info: 3000,
};

const MAX_TOASTS = 20;

let nextId = 0;
let nextSeq = 0;
const timers = new Map<number, () => void>();
const items = writable<ToastItem[]>([]);

let audioCtx: AudioContext | null = null;
let audioCtxTimer: ReturnType<typeof setTimeout> | null = null;

function getAudioCtx(): AudioContext {
  if (!audioCtx) {
    audioCtx = new AudioContext();
  }
  if (audioCtx.state === "suspended") {
    void audioCtx.resume().catch(() => {});
  }
  if (audioCtxTimer) clearTimeout(audioCtxTimer);
  audioCtxTimer = setTimeout(() => {
    audioCtx?.close().catch(() => {});
    audioCtx = null;
    audioCtxTimer = null;
  }, 5000);
  return audioCtx;
}

function playNotifySound(): void {
  try {
    const ctx = getAudioCtx();
    const now = ctx.currentTime;

    const master = ctx.createGain();
    master.gain.setValueAtTime(0.0001, now);
    master.gain.exponentialRampToValueAtTime(0.26, now + 0.006);
    master.gain.exponentialRampToValueAtTime(0.0001, now + 0.5);
    master.connect(ctx.destination);

    const tone = ctx.createBiquadFilter();
    tone.type = "lowpass";
    tone.frequency.setValueAtTime(4500, now);
    tone.frequency.exponentialRampToValueAtTime(2000, now + 0.5);
    tone.Q.setValueAtTime(0.3, now);
    tone.connect(master);

    const pop = (from: number, to: number, start: number, gain: number, dur: number): void => {
      const osc = ctx.createOscillator();
      const g = ctx.createGain();
      osc.type = "sine";
      osc.frequency.setValueAtTime(from, start);
      osc.frequency.exponentialRampToValueAtTime(to, start + 0.07);
      g.gain.setValueAtTime(0.0001, start);
      g.gain.exponentialRampToValueAtTime(gain, start + 0.01);
      g.gain.exponentialRampToValueAtTime(0.0001, start + dur);
      osc.connect(g);
      g.connect(tone);
      osc.onended = () => {
        osc.disconnect();
        g.disconnect();
      };
      osc.start(start);
      osc.stop(start + dur + 0.02);
    };

    pop(494, 659, now, 1, 0.22);
    pop(659, 988, now + 0.09, 0.8, 0.3);

    setTimeout(() => {
      try {
        tone.disconnect();
        master.disconnect();
      } catch {}
    }, 700);
  } catch {}
}

function dismiss(id: number) {
  const stop = timers.get(id);
  if (stop) stop();
  timers.delete(id);
  items.update((l) => l.filter((t) => t.id !== id));
}

function createDismissTimer(id: number, duration: number): void {
  const stop = timers.get(id);
  if (stop) stop();
  const timeout = setTimeout(() => dismiss(id), duration);
  timers.set(id, () => clearTimeout(timeout));
}

function push(message: string, kind: ToastKind = "info", duration = DEFAULT_DURATION[kind]) {
  const ms = duration > 0 ? duration : DEFAULT_DURATION[kind];
  let id: number | null = null;
  let play = false;

  items.update((l) => {
    const existing = l.find((toast) => toast.message === message && toast.kind === kind);
    if (existing) {
      id = existing.id;
      return l.map((toast) =>
        toast.id === existing.id ? { ...toast, duration: ms, seq: nextSeq++ } : toast,
      );
    }

    id = nextId++;
    play = true;
    const next = [...l, { id, message, kind, duration: ms, seq: nextSeq++ }];
    if (next.length <= MAX_TOASTS) return next;
    const drop = next[0];
    const stop = timers.get(drop.id);
    if (stop) stop();
    timers.delete(drop.id);
    return next.slice(1);
  });

  if (id === null) return;
  if (play) playNotifySound();
  createDismissTimer(id, ms);
}

export function pickToast(list: ToastItem[]): ToastItem | null {
  let best: ToastItem | null = null;
  for (const toast of list) {
    if (
      !best ||
      PRIORITY[toast.kind] > PRIORITY[best.kind] ||
      (PRIORITY[toast.kind] === PRIORITY[best.kind] && toast.seq > best.seq)
    ) {
      best = toast;
    }
  }
  return best;
}

export const toasts = {
  subscribe: items.subscribe,
  info: (m: string, d?: number) => push(m, "info", d),
  success: (m: string, d?: number) => push(m, "success", d),
  error: (m: string, d?: number) => push(m, "error", d),
  warning: (m: string, d?: number) => push(m, "warning", d),
  dismiss,
};
