<script lang="ts">
  import { Pause, Play, Repeat, Repeat1, Shuffle, SkipBack, SkipForward } from "lucide-svelte";
  import { getCurrentTrack, getIsTrackPlaying } from "@state/now-playing.svelte";
  import {
    getCurrentLoop,
    getCurrentShuffle,
    toggleLoop,
    toggleShuffle,
  } from "@state/player.svelte";
  import { next, prev, toggle } from "@lib/playback/playback.svelte";
  import { jamGuestRequest } from "@state/listen-together.svelte";
  import { t } from "@lib/i18n";

  function guestReq(cmd: unknown): boolean {
    return jamGuestRequest(cmd);
  }
  function onToggle(): void {
    if (!guestReq({ k: "toggle" })) toggle();
  }
  function onPrev(): void {
    if (!guestReq({ k: "prev" })) prev();
  }
  function onNext(): void {
    if (!guestReq({ k: "skip" })) next();
  }
</script>

<button
  class="icon-btn small"
  class:on={getCurrentShuffle()}
  onclick={toggleShuffle}
  aria-label={t("common.shuffle")}
  aria-pressed={getCurrentShuffle()}
>
  <Shuffle size={14} stroke-width={1.6} />
</button>
<button
  class="icon-btn"
  onclick={onPrev}
  aria-label={t("player.previous")}
  disabled={!getCurrentTrack()}
>
  <SkipBack size={15} fill="currentColor" stroke-width={0} />
</button>
<button
  class="play-btn"
  onclick={onToggle}
  aria-label={getIsTrackPlaying() ? t("common.pause") : t("common.play")}
  disabled={!getCurrentTrack()}
>
  <span class="p-icon" class:show={getIsTrackPlaying()}>
    <Pause size={16} fill="currentColor" stroke-width={0} />
  </span>
  <span class="p-icon" class:show={!getIsTrackPlaying()}>
    <Play size={16} fill="currentColor" stroke-width={0} />
  </span>
</button>
<button
  class="icon-btn"
  onclick={onNext}
  aria-label={t("player.next")}
  disabled={!getCurrentTrack()}
>
  <SkipForward size={15} fill="currentColor" stroke-width={0} />
</button>
<button
  class="icon-btn small"
  class:on={getCurrentLoop() !== "off"}
  onclick={toggleLoop}
  aria-label={getCurrentLoop() === "one"
    ? t("player.repeatOne")
    : getCurrentLoop() === "all"
      ? t("player.repeatAll")
      : t("player.repeatOff")}
  aria-pressed={getCurrentLoop() !== "off"}
>
  {#if getCurrentLoop() === "one"}
    <Repeat1 size={14} stroke-width={1.6} />
  {:else}
    <Repeat size={14} stroke-width={1.6} />
  {/if}
</button>

<style>
  .icon-btn {
    flex-shrink: 0;
    width: 32px;
    height: 32px;
    border-radius: var(--radius-md);
    background: var(--bg-raise);
    border: 1px solid var(--line);
    color: var(--tc-icon-color, var(--faint));
    opacity: var(--tc-idle-opacity, 1);
    transform: rotate(45deg);
    transition:
      transform 0.15s,
      color 0.15s,
      background 0.15s,
      border-color 0.15s,
      box-shadow 0.15s;
  }

  .icon-btn.small {
    width: 28px;
    height: 28px;
    border-radius: 5px;
  }

  .icon-btn :global(svg) {
    transform: rotate(-45deg);
  }

  .icon-btn:hover:not(:disabled) {
    color: var(--text);
    background: var(--hover-surface);
    border-color: var(--hover-border);
    box-shadow: var(--shadow-sm);
  }

  .icon-btn.on {
    color: var(--accent);
  }

  .icon-btn:disabled {
    opacity: var(--tc-disabled-opacity, var(--tc-idle-opacity, 1));
    cursor: default;
  }

  .play-btn {
    flex-shrink: 0;
    position: relative;
    width: 40px;
    height: 40px;
    border-radius: var(--radius-md);
    background: var(--accent);
    color: var(--accent-text);
    display: flex;
    align-items: center;
    justify-content: center;
    opacity: var(--tc-idle-opacity, 1);
    transform: rotate(45deg);
    transition:
      background 0.15s,
      transform 0.1s,
      box-shadow 0.15s;
  }

  .play-btn .p-icon {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    opacity: 0;
    transition: opacity 0.18s ease-out;
  }

  .play-btn .p-icon.show {
    opacity: 1;
  }

  .play-btn :global(svg) {
    transform: rotate(-45deg);
  }

  .play-btn:hover:not(:disabled) {
    background: color-mix(in srgb, var(--accent) 82%, var(--text));
    box-shadow: 0 0 0 4px color-mix(in srgb, var(--accent) 22%, transparent);
  }

  .play-btn:active:not(:disabled) {
    transform: rotate(45deg) scale(0.92);
  }

  .play-btn:disabled {
    opacity: 0.4;
    cursor: default;
  }
</style>
