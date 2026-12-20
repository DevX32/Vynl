<script lang="ts">
  import { onDestroy } from "svelte";
  import { getCurrentTime, getCurrentTrack, setSeekDragging } from "@state/now-playing.svelte";
  import {
    cancelSeek,
    seekFlush,
    seekOffset,
    seekRatio,
    seekToTime,
  } from "@lib/playback/playback.svelte";
  import { pointerRatio } from "@lib/ui/pointer";
  import { t } from "@lib/i18n";
  import { isJamGuestControl, jamGuestRequest } from "@state/listen-together.svelte";

  let seekDur = $derived(getCurrentTrack()?.duration ?? 0);
  let canSeek = $derived(seekDur > 0);

  let el = $state<HTMLDivElement | undefined>();
  let dragging = $state(false);
  let dragPct = $state<number | null>(null);
  let dragGuest = false;
  let lastX = 0;

  let pct = $derived(
    dragging && dragPct !== null
      ? dragPct
      : canSeek
        ? Math.min(Math.max(getCurrentTime() / seekDur, 0) * 100, 100)
        : 0,
  );

  function onSeek(e: PointerEvent): void {
    if (!el) return;
    lastX = e.clientX;
    const ratio = pointerRatio(el, e.clientX);
    if (dragGuest) {
      dragPct = ratio * 100;
      return;
    }
    seekRatio(ratio, seekDur);
  }

  function endSeekDrag(e?: PointerEvent): void {
    if (!dragging) return;
    const x = e?.clientX ?? lastX;
    if (isJamGuestControl()) {
      cancelSeek(false);
      const pos =
        el && x
          ? pointerRatio(el, x) * seekDur
          : dragPct !== null
            ? (dragPct / 100) * seekDur
            : getCurrentTime();
      if (jamGuestRequest({ k: "seek", pos })) seekToTime(pos, true);
    } else if (dragGuest) {
      if (el && x) seekRatio(pointerRatio(el, x), seekDur);
      seekFlush();
    } else {
      seekFlush();
    }
    dragGuest = false;
    dragPct = null;
    setSeekDragging(false);
    dragging = false;
    if (e && el?.hasPointerCapture(e.pointerId)) {
      el.releasePointerCapture(e.pointerId);
    }
  }

  function onKey(e: KeyboardEvent): void {
    if (!canSeek) return;
    if (e.key === "ArrowRight" || e.key === "ArrowLeft") {
      e.preventDefault();
      e.stopPropagation();
      if (e.repeat) return;
      const delta = e.key === "ArrowRight" ? seekDur / 20 : -seekDur / 20;
      if (isJamGuestControl()) {
        const pos = Math.max(0, getCurrentTime() + delta);
        if (jamGuestRequest({ k: "seek", pos })) seekToTime(pos, true);
      } else {
        seekOffset(delta);
      }
    }
  }

  onDestroy(() => {
    if (!dragging) return;
    cancelSeek(dragGuest || isJamGuestControl() ? false : true);
    setSeekDragging(false);
    dragging = false;
  });
</script>

<div
  class="seek"
  class:active={dragging}
  bind:this={el}
  onpointerdown={(e) => {
    if (!el || !canSeek) return;
    dragging = true;
    dragGuest = isJamGuestControl();
    setSeekDragging(true);
    el.setPointerCapture(e.pointerId);
    onSeek(e);
  }}
  onpointermove={(e) => {
    if (dragging && canSeek) onSeek(e);
  }}
  onpointerup={endSeekDrag}
  onpointercancel={endSeekDrag}
  onlostpointercapture={() => endSeekDrag()}
  role="slider"
  aria-label={t("player.seek")}
  aria-valuemin="0"
  aria-valuemax={seekDur}
  aria-valuenow={canSeek ? Math.round(getCurrentTime()) : 0}
  aria-disabled={!canSeek}
  tabindex="0"
  onkeydown={onKey}
>
  <div class="seek-fill" style:width={`${pct}%`}></div>
  <div class="seek-thumb" style:left={`${pct}%`}></div>
</div>

<style>
  .seek {
    flex: 1;
    min-width: 0;
    height: 16px;
    position: relative;
    cursor: pointer;
    display: flex;
    align-items: center;
    border-radius: var(--radius-xs);
    transition: opacity 0.15s;
    touch-action: none;
  }

  .seek[aria-disabled="true"] {
    cursor: default;
  }

  .seek::before {
    content: "";
    position: absolute;
    left: 0;
    right: 0;
    height: 3px;
    border-radius: var(--radius-sm);
    background: var(--line-strong);
  }

  .seek-fill {
    position: absolute;
    left: 0;
    top: 50%;
    height: 3px;
    border-radius: var(--radius-sm);
    background: var(--accent);
    pointer-events: none;
    transform: translateY(-50%);
    transition: width 0.1s linear;
  }

  .seek.active .seek-fill {
    transition: none;
  }

  .seek-thumb {
    position: absolute;
    top: 50%;
    width: 9px;
    height: 9px;
    border-radius: var(--radius-xs);
    background: var(--accent);
    transform: translate(-50%, -50%) rotate(45deg);
    pointer-events: none;
    opacity: 0;
    transition:
      opacity 0.18s ease-out,
      box-shadow 0.18s ease-out,
      left 0.1s linear;
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 20%, transparent);
  }

  .seek.active .seek-thumb {
    transition:
      opacity 0.18s ease-out,
      box-shadow 0.18s ease-out;
  }

  .seek:hover .seek-thumb,
  .seek.active .seek-thumb {
    opacity: 1;
  }
</style>
