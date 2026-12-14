import { getCurrentWindow } from "@tauri-apps/api/window";
import { listen } from "@tauri-apps/api/event";
import { toggle, next, prev, setVolumeAt, seekToTime } from "@lib/playback/playback.svelte";
import {
  onLoopChange,
  onLyricsChange,
  onShuffleChange,
  onVolumeChange,
  toggleLoop,
  toggleLyrics,
  toggleMute,
  toggleShuffle,
} from "@state/player.svelte";
import {
  getCurrentMiniSnapshot,
  MINI_COMMAND_EVENT,
  MINI_REQUEST_STATE_EVENT,
  sendMiniState,
} from "@lib/app/mini-sync";
import type { MiniCommand } from "@lib/api/types";

export function initMiniBridge(): () => void {
  let offCommand: (() => void) | null = null;
  let offRequest: (() => void) | null = null;
  let disposed = false;

  const applyCommand = (cmd: MiniCommand): void => {
    if (!cmd || typeof cmd !== "object") return;
    switch (cmd.type) {
      case "toggle":
        toggle();
        break;
      case "next":
        next();
        break;
      case "prev":
        prev();
        break;
      case "toggleMute":
        toggleMute();
        break;
      case "toggleShuffle":
        toggleShuffle();
        break;
      case "toggleLoop":
        toggleLoop();
        break;
      case "toggleLyrics":
        toggleLyrics();
        break;
      case "seek":
        if (Number.isFinite(cmd.value)) seekToTime(cmd.value);
        break;
      case "volume":
        if (Number.isFinite(cmd.value)) setVolumeAt(cmd.value);
        break;
      case "expand":
        void (async () => {
          try {
            const win = getCurrentWindow();
            await win.unminimize();
            await win.show();
            await win.setFocus();
          } catch (e) {
            console.warn("mini expand failed:", e);
          }
        })();
        break;
    }
  };

  void listen<MiniCommand>(MINI_COMMAND_EVENT, (e) => applyCommand(e.payload)).then((fn) => {
    if (disposed) fn();
    else offCommand = fn;
  });

  void listen<unknown>(MINI_REQUEST_STATE_EVENT, () => {
    sendMiniState(getCurrentMiniSnapshot());
  }).then((fn) => {
    if (disposed) fn();
    else offRequest = fn;
  });

  const offVolume = onVolumeChange(() => sendMiniState(getCurrentMiniSnapshot()));
  const offShuffle = onShuffleChange(() => sendMiniState(getCurrentMiniSnapshot()));
  const offLoop = onLoopChange(() => sendMiniState(getCurrentMiniSnapshot()));
  const offLyrics = onLyricsChange(() => sendMiniState(getCurrentMiniSnapshot()));

  sendMiniState(getCurrentMiniSnapshot());

  return () => {
    disposed = true;
    offCommand?.();
    offRequest?.();
    offVolume();
    offShuffle();
    offLoop();
    offLyrics();
  };
}
