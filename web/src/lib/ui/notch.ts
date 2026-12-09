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

const NOTIFY_PARTIALS = [
  { ratio: 1, level: 0.72, decay: 1 },
  { ratio: 2.003, level: 0.18, decay: 0.48 },
  { ratio: 3.01, level: 0.06, decay: 0.25 },
] as const;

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

    const filter = ctx.createBiquadFilter();
    filter.type = "lowpass";
    filter.frequency.setValueAtTime(2800, now);
    filter.frequency.exponentialRampToValueAtTime(1600, now + 0.36);
    filter.Q.setValueAtTime(0.45, now);
    filter.connect(ctx.destination);

    const panners: StereoPannerNode[] = [];

    const playNote = (frequency: number, start: number, pan: number, duration: number): void => {
      let output: AudioNode = filter;
      if (typeof ctx.createStereoPanner === "function") {
        const panner = ctx.createStereoPanner();
        panner.pan.setValueAtTime(pan, start);
        panner.connect(filter);
        panners.push(panner);
        output = panner;
      }

      for (const partial of NOTIFY_PARTIALS) {
        const oscillator = ctx.createOscillator();
        const gain = ctx.createGain();
        const partialFrequency = frequency * partial.ratio;
        const decay = duration * partial.decay;
        oscillator.type = "sine";
        oscillator.frequency.setValueAtTime(partialFrequency * 1.002, start);
        oscillator.frequency.exponentialRampToValueAtTime(
          partialFrequency,
          start + Math.min(0.04, decay),
        );
        gain.gain.setValueAtTime(0.0001, start);
        gain.gain.exponentialRampToValueAtTime(0.065 * partial.level, start + 0.014);
        gain.gain.exponentialRampToValueAtTime(0.0001, start + decay);
        oscillator.connect(gain);
        gain.connect(output);
        oscillator.onended = () => {
          oscillator.disconnect();
          gain.disconnect();
        };
        oscillator.start(start);
        oscillator.stop(start + decay + 0.02);
      }
    };

    playNote(523.25, now, -0.18, 0.3);
    playNote(392, now + 0.085, 0, 0.27);
    playNote(523.25, now + 0.17, 0.18, 0.3);

    setTimeout(() => {
      for (const panner of panners) {
        try {
          panner.disconnect();
        } catch {}
      }
      try {
        filter.disconnect();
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
