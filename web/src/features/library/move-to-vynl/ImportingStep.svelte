<script lang="ts">
  import { Disc3 } from "lucide-svelte";
  import type { Collection } from "@lib/api/types";
  import { t } from "@lib/i18n";
  import Button from "@components/Button.svelte";
  import StageList from "./StageList.svelte";
  import type { StageView } from "./model";

  let {
    collection,
    stages,
    cancelRequested,
    coverFailed = $bindable(false),
    onCancel,
  }: {
    collection: Collection | null;
    stages: StageView[];
    cancelRequested: boolean;
    coverFailed?: boolean;
    onCancel: () => void;
  } = $props();

  const importLabel = $derived(collection?.title ?? "");
</script>

<div class="importing">
  {#if collection?.cover && !coverFailed}
    <img
      class="brief-cover importing-cover"
      src={collection.cover}
      alt=""
      referrerpolicy="no-referrer"
      loading="lazy"
      onerror={() => (coverFailed = true)}
    />
  {:else}
    <div class="brief-cover importing-cover placeholder">
      <Disc3 size={22} stroke-width={1.2} />
    </div>
  {/if}
  <p class="importing-label">{importLabel}</p>
  <StageList {stages} />
  <Button variant="ghost" onclick={onCancel} disabled={cancelRequested}>
    {t("common.cancel")}
  </Button>
</div>

<style>
  .importing {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    padding: 28px 24px 30px;
    color: var(--accent);
    text-align: center;
  }

  .brief-cover {
    width: 48px;
    height: 48px;
    border-radius: var(--radius-sm);
    object-fit: cover;
    flex-shrink: 0;
    background: var(--bg-raise);
    border: 1px solid var(--line);
  }

  .brief-cover.placeholder {
    display: grid;
    place-items: center;
    color: var(--faint);
  }

  .importing-cover {
    width: 72px;
    height: 72px;
    border-radius: var(--radius-sm);
    object-fit: cover;
  }

  .importing-label {
    margin: 0;
    max-width: 100%;
    font-size: 13px;
    font-weight: 500;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .importing :global(.stages) {
    width: 100%;
    text-align: left;
  }
</style>
