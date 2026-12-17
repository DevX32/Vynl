<script lang="ts">
  import { onMount } from "svelte";
  import { fade } from "svelte/transition";
  import { refreshLibrary } from "@state/library.svelte";
  import { getCurrentTrack, getIsTrackPlaying } from "@state/now-playing.svelte";
  import { clearPlayError, seekOffset } from "@lib/playback/playback.svelte";
  import { isInputField, shouldYieldToTarget } from "@state/shortcuts.svelte";
  import { getCurrentPlayError } from "@state/player.svelte";
  import { getLyricsOpen, closeLyrics, toggleLyrics } from "@state/player.svelte";
  import NowPlayingArt from "./NowPlayingArt.svelte";
  import LyricsPage from "../lyrics/LyricsPage.svelte";
  import ArtBackdrop from "../../components/ArtBackdrop.svelte";

  let {
    active,
    fullscreen = false,
  }: {
    active: boolean;
    fullscreen?: boolean;
  } = $props();

  let scanning = $state(false);

  const playError = $derived(getCurrentPlayError());

  const track = $derived(getCurrentTrack());

  async function refresh(): Promise<void> {
    scanning = true;
    clearPlayError();
    try {
      await refreshLibrary();
    } catch (e) {
      console.warn("refreshLibrary failed:", e);
    } finally {
      scanning = false;
    }
  }

  $effect(() => {
    if (active) void refresh();
  });

  onMount(() => {
    const onKey = (e: KeyboardEvent): void => {
      if (!active || e.repeat || e.defaultPrevented) return;
      if (isInputField(e.target) || shouldYieldToTarget(e)) return;
      if (e.key === "Escape" && getLyricsOpen()) {
        if (fullscreen) return;
        closeLyrics();
      } else if (e.key === "ArrowRight") {
        e.preventDefault();
        seekOffset(5);
      } else if (e.key === "ArrowLeft") {
        e.preventDefault();
        seekOffset(-5);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });
</script>

<section class="player-page" class:lyrics-open={getLyricsOpen()}>
  {#if track?.cover}
    <ArtBackdrop path={track.cover} showGlow={true} />
  {/if}
  <div class="stage">
    {#if getLyricsOpen()}
      <div class="stage-pane" in:fade={{ duration: 180, delay: 120 }} out:fade={{ duration: 120 }}>
        <LyricsPage onclose={closeLyrics} fullscreen={true} />
      </div>
    {:else}
      <div class="stage-pane" in:fade={{ duration: 180, delay: 120 }} out:fade={{ duration: 120 }}>
        <NowPlayingArt
          current={track}
          playing={getIsTrackPlaying()}
          {playError}
          {scanning}
          lyricsOpen={false}
          onToggleLyrics={toggleLyrics}
          showLyricsButton={false}
        />
      </div>
    {/if}
  </div>
</section>

<style>
  .player-page {
    height: 100%;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    min-width: 0;
    min-height: 0;
    overflow: clip;
    position: relative;
  }

  .stage {
    grid-column: 1;
    grid-row: 1;
    min-height: 0;
    min-width: 0;
    display: grid;
    position: relative;
    z-index: 2;
    padding: 24px;
  }

  .stage-pane {
    grid-area: 1 / 1;
    min-height: 0;
    min-width: 0;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .player-page.lyrics-open .stage-pane {
    align-items: stretch;
    justify-content: stretch;
  }

  .stage :global(.lyrics-page.fullscreen) {
    width: 100%;
    height: 100%;
    padding: 0;
  }
</style>
