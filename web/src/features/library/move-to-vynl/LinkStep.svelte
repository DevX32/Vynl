<script lang="ts">
  import { Link2, LoaderCircle, AlertCircle, FileUp } from "lucide-svelte";
  import { t } from "@lib/i18n";
  import Button from "@components/Button.svelte";
  import StageList from "./StageList.svelte";
  import { looksValid, type StageView } from "./model";

  let {
    url = $bindable(""),
    resolving,
    pickingFile,
    error,
    stages,
    onResolve,
    onPickM3u,
    onClose,
  }: {
    url: string;
    resolving: boolean;
    pickingFile: boolean;
    error: string | null;
    stages: StageView[];
    onResolve: () => void;
    onPickM3u: () => void;
    onClose: () => void;
  } = $props();
</script>

<div class="body">
  <p class="description">{t("moveToVynl.description")}</p>
  <StageList {stages} />
  <div class="input-wrap" class:warn={url.trim() !== "" && !looksValid(url)}>
    <Link2 size={15} stroke-width={1.75} />
    <input
      class="link-input"
      type="text"
      placeholder={t("moveToVynl.placeholder")}
      bind:value={url}
      disabled={resolving}
      spellcheck={false}
      autocomplete="off"
      autocapitalize="off"
      onkeydown={(e) => {
        if (e.key === "Enter") onResolve();
      }}
    />
  </div>
  <div class="source-actions">
    <Button variant="ghost" class="wide" onclick={onPickM3u} disabled={resolving || pickingFile}>
      {#if pickingFile}
        <LoaderCircle size={13} stroke-width={2} class="spin" />
      {:else}
        <FileUp size={13} stroke-width={2} />
      {/if}
      <span>{t("moveToVynl.importM3u")}</span>
    </Button>
  </div>
  {#if error}
    <div class="error" role="alert">
      <AlertCircle size={13} stroke-width={1.75} />
      <span>{error}</span>
    </div>
  {/if}
</div>
<footer class="foot">
  <Button variant="ghost" onclick={onClose} disabled={resolving}>
    {t("common.cancel")}
  </Button>
  <Button
    variant="primary"
    disabled={resolving || pickingFile || url.trim().length === 0}
    onclick={onResolve}
  >
    {#if resolving}
      <LoaderCircle size={14} stroke-width={2} class="spin" />
    {/if}
    <span>{t("moveToVynl.continue")}</span>
  </Button>
</footer>

<style>
  .body {
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .description {
    margin: 0;
    font-size: 12px;
    line-height: 1.5;
    color: var(--dim);
  }

  .input-wrap {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 40px;
    padding: 0 12px;
    border-radius: var(--radius-sm);
    background: var(--bg-raise);
    border: 1px solid var(--line-strong);
    color: var(--faint);
    transition: border-color 0.15s;
  }

  .input-wrap.warn {
    border-color: color-mix(in srgb, var(--red) 45%, transparent);
  }

  .input-wrap:has(:disabled) {
    opacity: 0.6;
  }

  .link-input {
    flex: 1;
    min-width: 0;
    background: none;
    border: none;
    outline: none;
    font-size: 12px;
    color: var(--text);
  }

  .link-input:disabled {
    color: var(--dim);
    cursor: default;
  }

  .link-input::placeholder {
    color: var(--faint);
  }

  .error {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    padding: 9px 11px;
    border: 1px solid var(--danger-border);
    border-radius: var(--radius-sm);
    background: color-mix(in srgb, var(--red) 6%, transparent);
    color: var(--red);
    font-size: 11px;
    line-height: 1.45;
  }

  .source-actions {
    display: flex;
    gap: 8px;
  }

  .foot {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding: 10px 16px 14px;
    border-top: 1px solid var(--line);
    flex-shrink: 0;
  }

  :global(.btn.wide) {
    width: 100%;
  }
</style>
