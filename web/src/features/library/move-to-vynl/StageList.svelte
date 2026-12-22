<script lang="ts">
  import { Check, LoaderCircle } from "lucide-svelte";
  import { t } from "@lib/i18n";
  import type { StageView } from "./model";

  let { stages }: { stages: StageView[] } = $props();
</script>

<ul class="stages" aria-label={t("moveToVynl.stages")}>
  {#each stages as stage (stage.key)}
    <li class="stage {stage.status}">
      <span class="stage-icon" aria-hidden="true">
        {#if stage.status === "done"}
          <Check size={13} stroke-width={2} />
        {:else if stage.status === "active"}
          <LoaderCircle size={13} stroke-width={2} class="spin" />
        {:else}
          <span class="stage-dot"></span>
        {/if}
      </span>
      <span class="stage-label">{stage.label}</span>
      <span class="stage-count mono">{stage.detail}</span>
      {#if stage.status === "active" && stage.total > 0}
        <span
          class="stage-bar"
          role="progressbar"
          aria-valuenow={stage.done}
          aria-valuemin={0}
          aria-valuemax={stage.total}
          aria-label={stage.label}
        >
          <span
            class="stage-fill"
            style:width={`${Math.min(100, Math.round((stage.done / stage.total) * 100))}%`}
          ></span>
        </span>
      {/if}
    </li>
  {/each}
</ul>

<style>
  .stages {
    list-style: none;
    margin: 0;
    padding: 12px 0 0;
    display: flex;
    flex-direction: column;
    gap: 9px;
    border-top: 1px solid var(--line);
  }

  .stage {
    display: grid;
    grid-template-columns: 18px 1fr auto;
    column-gap: 10px;
    align-items: center;
    color: var(--faint);
  }

  .stage.done {
    color: var(--dim);
  }

  .stage.active {
    color: var(--text);
  }

  .stage-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--faint);
  }

  .stage.done .stage-icon {
    color: var(--green);
  }

  .stage.active .stage-icon {
    color: var(--accent);
  }

  .stage-dot {
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--line-strong);
  }

  .stage-label {
    font-size: 12px;
    line-height: 18px;
  }

  .stage-count {
    font-size: 10px;
    color: var(--faint);
    font-variant-numeric: tabular-nums;
  }

  .stage.active .stage-count {
    color: var(--accent);
  }

  .stage-bar {
    grid-column: 2 / 4;
    height: 3px;
    border-radius: var(--radius-xs);
    background: var(--bg-raise);
    overflow: hidden;
    margin-top: 2px;
  }

  .stage-fill {
    display: block;
    height: 100%;
    background: var(--accent);
    transition: width 0.2s ease;
  }
</style>
