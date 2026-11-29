<script lang="ts">
  import { toasts } from "../lib/notch";
  import { notchProgress } from "../lib/notchProgress";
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

  const toast = $derived($toasts.at(-1) ?? null);
  const Icon = $derived(toast ? (icons[toast.kind] ?? Info) : Info);
  const progress = $derived($notchProgress);
</script>

<div class="notch-wrap" aria-live="polite" aria-atomic="false">
  {#if progress.active}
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
            <Plus size={16} strokeWidth={2.2} />
          {:else}
            <Download size={16} strokeWidth={2.2} />
          {/if}
        </span>
        <p class="msg">
          {progress.mode === "add"
            ? t("catalogue.adding", { done: progress.done, total: progress.total })
            : t("catalogue.downloading", { done: progress.done, total: progress.total })}
        </p>
      </div>
      <div class="bar" aria-hidden="true">
        <span class="bar-fill" style:width={`${progress.total > 0 ? Math.round((progress.done / progress.total) * 100) : 0}%`}></span>
      </div>
    </div>
  {:else if toast}
    {@const current = toast}
    <div
      class="notch"
      style:--tone={tone[current.kind] ?? tone.info}
      role={current.kind === "error" ? "alert" : "status"}
      in:fly={{ y: -12, duration: calm ? 0 : 200 }}
      out:fly={{ y: -8, duration: calm ? 0 : 140 }}
      onclick={() => toasts.dismiss(current.id)}
    >
      <span class="icon" aria-hidden="true">
        <Icon size={16} strokeWidth={2.2} />
      </span>
      <p class="msg">{current.message}</p>
    </div>
  {/if}
</div>

<style>
  .notch-wrap {
    position: fixed;
    top: 0;
    left: 0;
    right: 0;
    display: flex;
    justify-content: center;
    z-index: var(--z-toast);
    pointer-events: none;
  }
  .notch {
    pointer-events: auto;
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: 10px;
    max-width: min(600px, calc(100vw - 20px));
    padding: 11px 16px 13px 14px;
    border-radius: 0 0 6px 6px;
    background: linear-gradient(180deg, #111 0%, #0a0a0a 100%);
    color: #f5f5f5;
    border: 1px solid rgba(255, 255, 255, 0.1);
    border-top: none;
    box-shadow: 0 12px 40px rgba(0, 0, 0, 0.5);
    cursor: pointer;
    overflow: hidden;
  }
  .notch.notch-progress {
    flex-direction: column;
    align-items: stretch;
    gap: 8px;
    cursor: default;
  }
  .progress-row {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .bar {
    width: 100%;
    height: 3px;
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
    width: 28px;
    height: 28px;
    border-radius: 4px;
    background: color-mix(in srgb, var(--tone) 18%, transparent);
    color: var(--tone);
  }
  .msg {
    margin: 0;
    font-size: 13px;
    line-height: 1.4;
    font-weight: 500;
    color: #f2f2f2;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 52ch;
  }
</style>
