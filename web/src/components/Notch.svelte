<script lang="ts">
  import { toasts } from "../lib/notch";
  import { notchProgress, hideNotchProgress, showNotchProgress } from "../lib/notchProgress";
  import {
    AlertTriangle,
    Check,
    Download,
    Info,
    Plus,
    X,
  } from "lucide-svelte";
  import { fly } from "svelte/transition";
  import { t } from "@lib/i18n";

  const tone: Record<string, string> = {
    success: "var(--green)",
    error: "var(--red)",
    warning: "var(--amber)",
    info: "var(--accent)",
  };

  const icons: Record<string, typeof Check> = {
    success: Check,
    error: X,
    warning: AlertTriangle,
    info: Info,
  };

  const calm =
    typeof window !== "undefined" &&
    window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  let { right = 152 }: { right?: number } = $props();

  let splashActive = $state(typeof document !== "undefined" && !!document.getElementById("splash"));
  $effect(() => {
    if (!splashActive || typeof document === "undefined") return;
    const splash = document.getElementById("splash");
    if (!splash) { splashActive = false; return; }
    const obs = new MutationObserver(() => {
      if (!document.getElementById("splash")) splashActive = false;
    });
    obs.observe(document.body, { childList: true });
    return () => obs.disconnect();
  });

  const toast = $derived($toasts.at(-1) ?? null);
  const Icon = $derived(toast ? (icons[toast.kind] ?? Info) : Info);
  const progress = $derived($notchProgress);
</script>

<div
  class="notch-wrap"
  class:hit={progress.active && progress.hidden}
  style:right={`${right}px`}
  aria-live="polite"
  aria-atomic="false"
>
  {#if !splashActive && progress.active && !progress.hidden}
    <div
      class="notch notch-progress"
      style:--tone="var(--accent)"
      role="status"
      in:fly={{ y: -12, duration: calm ? 0 : 200 }}
      out:fly={{ y: -8, duration: calm ? 0 : 140 }}
    >
      <div class="progress-row">
        <span class="icon" aria-hidden="true">
          {#if progress.mode === "add"}
            <Plus size={14} strokeWidth={2.2} />
          {:else}
            <Download size={14} strokeWidth={2.2} />
          {/if}
        </span>
        <p class="msg">
          {progress.mode === "add"
            ? t("catalogue.adding", { done: progress.done, total: progress.total })
            : t("catalogue.downloading", { done: progress.done, total: progress.total })}
        </p>
        <button class="close" aria-label={t("common.close")} onclick={hideNotchProgress}>
          <X size={12} strokeWidth={2.2} />
        </button>
      </div>
      <div class="bar" aria-hidden="true">
        <span class="bar-fill" style:width={`${progress.total > 0 ? Math.round((progress.done / progress.total) * 100) : 0}%`}></span>
      </div>
    </div>
  {:else if !splashActive && progress.active && progress.hidden}
    <button type="button" class="notch-peek" style:--tone="var(--accent)" aria-label="Show progress" title="Show progress" onclick={showNotchProgress} in:fly={{ y: -8, duration: calm ? 0 : 160 }} out:fly={{ y: -6, duration: calm ? 0 : 120 }}>
      <span class="peek-dot" aria-hidden="true"></span>
    </button>
  {:else if !splashActive && toast}
    {@const current = toast}
    <button
      type="button"
      class="notch"
      style:--tone={tone[current.kind] ?? tone.info}
      aria-label={current.message}
      in:fly={{ y: -12, duration: calm ? 0 : 200 }}
      out:fly={{ y: -8, duration: calm ? 0 : 140 }}
      onclick={() => toasts.dismiss(current.id)}
    >
      <span class="icon" aria-hidden="true">
        <Icon size={14} strokeWidth={2.2} />
      </span>
      <p class="msg">{current.message}</p>
    </button>
  {/if}
</div>

<style>
  .notch-wrap {
    position: absolute;
    top: 0;
    right: 152px;
    display: flex;
    justify-content: flex-end;
    z-index: var(--z-toast);
    pointer-events: none;
  }
  .notch-wrap.hit {
    pointer-events: auto;
  }
  .notch-peek {
    pointer-events: auto;
    display: grid;
    place-items: center;
    width: 44px;
    height: 16px;
    padding: 0;
    border-radius: 0 0 6px 6px;
    background: linear-gradient(180deg, #111 0%, #0a0a0a 100%);
    border: 1px solid rgba(255, 255, 255, 0.1);
    border-top: none;
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.35);
    cursor: pointer;
  }
  .peek-dot {
    width: 16px;
    height: 3px;
    border-radius: 999px;
    background: var(--tone);
    animation: peek-bob 1.8s ease-in-out infinite;
  }
  @keyframes peek-bob {
    0%, 100% { transform: translateY(0); opacity: 0.7; }
    50% { transform: translateY(2px); opacity: 1; }
  }
  @media (prefers-reduced-motion: reduce) {
    .peek-dot { animation: none; opacity: 0.85; }
  }
  .notch {
    pointer-events: auto;
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    max-width: min(420px, calc(100vw - 20px));
    padding: 7px 12px 8px 10px;
    border-radius: 0 0 6px 6px;
    background: linear-gradient(180deg, #111 0%, #0a0a0a 100%);
    color: #f5f5f5;
    border: 1px solid rgba(255, 255, 255, 0.1);
    border-top: none;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.45);
    cursor: pointer;
    overflow: hidden;
    font: inherit;
    text-align: left;
  }
  .notch.notch-progress {
    flex-direction: column;
    align-items: stretch;
    gap: 6px;
    cursor: default;
  }
  .progress-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .bar {
    width: 100%;
    height: 2px;
    border-radius: 999px;
    background: rgba(255, 255, 255, 0.12);
    overflow: hidden;
  }
  .bar-fill {
    display: block;
    height: 100%;
    border-radius: 999px;
    background: var(--tone);
    transition: width 120ms ease;
  }

  .icon {
    flex-shrink: 0;
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 4px;
    background: color-mix(in srgb, var(--tone) 18%, transparent);
    color: var(--tone);
  }
  .msg {
    margin: 0;
    flex: 1;
    min-width: 0;
    font-size: 12px;
    line-height: 1.35;
    font-weight: 500;
    color: #f2f2f2;
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
    overflow-wrap: anywhere;
  }
  .close {
    flex-shrink: 0;
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    border-radius: 4px;
    color: rgba(255, 255, 255, 0.55);
  }
  .close:hover {
    color: #fff;
    background: rgba(255, 255, 255, 0.08);
  }
</style>
