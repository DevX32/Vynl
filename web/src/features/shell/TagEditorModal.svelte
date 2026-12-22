<script lang="ts">
  import { t } from "@lib/i18n";
  import { toasts } from "@lib/ui/notch";
  import { friendlyError } from "@lib/util/errors";
  import ModalShell from "@components/ModalShell.svelte";
  import Button from "@components/Button.svelte";
  import { vynl } from "@lib/api/vynl";
  import type { TrackTags } from "@lib/api/types";
  import { closeTagEditor, getTagEditorPath } from "@state/tag-editor.svelte";

  const path = $derived(getTagEditorPath());

  let title = $state("");
  let artist = $state("");
  let album = $state("");
  let year = $state("");
  let trackNumber = $state("");
  let genre = $state("");
  let comment = $state("");
  let loading = $state(false);
  let saving = $state(false);

  $effect(() => {
    const p = path;
    if (!p) return;
    loading = true;
    void vynl
      .libraryReadTags(p)
      .then((tags: TrackTags) => {
        title = tags.title ?? "";
        artist = tags.artist ?? "";
        album = tags.album ?? "";
        year = tags.year != null ? String(tags.year) : "";
        trackNumber = tags.trackNumber != null ? String(tags.trackNumber) : "";
        genre = tags.genre ?? "";
        comment = tags.comment ?? "";
      })
      .catch((e) => {
        toasts.error(friendlyError(e, t("common.failed")));
      })
      .finally(() => {
        loading = false;
      });
  });

  function parseOptionalInt(raw: string, min: number, max: number): number | null | undefined {
    const text = raw.trim();
    if (!text) return null;
    if (!/^\d+$/.test(text)) return undefined;
    const value = Number(text);
    return Number.isSafeInteger(value) && value >= min && value <= max ? value : undefined;
  }

  const parsedYear = $derived(parseOptionalInt(year, 0, 9999));
  const parsedTrack = $derived(parseOptionalInt(trackNumber, 0, 9999));
  const invalidNumbers = $derived(parsedYear === undefined || parsedTrack === undefined);

  async function save(): Promise<void> {
    const p = path;
    if (!p || invalidNumbers || saving) return;
    saving = true;
    try {
      const tags: TrackTags = {
        title: title.trim() || null,
        artist: artist.trim() || null,
        album: album.trim() || null,
        year: parsedYear ?? null,
        trackNumber: parsedTrack ?? null,
        genre: genre.trim() || null,
        comment: comment.trim() || null,
      };
      await vynl.libraryWriteTags(p, tags);
      toasts.success(t("library.tagsSaved"));
      closeTagEditor();
    } catch (e) {
      toasts.error(e instanceof Error ? e.message : String(e));
    } finally {
      saving = false;
    }
  }
</script>

<ModalShell
  title={t("library.editTags")}
  ariaLabel={t("library.editTags")}
  onClose={closeTagEditor}
  closeDisabled={saving}
  panelClass="tag-editor-panel"
>
  <div class="body">
    {#if loading}
      <div class="loading mono">{t("common.loading")}</div>
    {:else}
      <div class="field">
        <label class="label mono" for="tag-title">
          {t("common.titleLabel")}
        </label>
        <input id="tag-title" class="text" bind:value={title} />
      </div>
      <div class="field">
        <label class="label mono" for="tag-artist">
          {t("common.artistLabel")}
        </label>
        <input id="tag-artist" class="text" bind:value={artist} />
      </div>
      <div class="field">
        <label class="label mono" for="tag-album">{t("common.album")}</label>
        <input id="tag-album" class="text" bind:value={album} />
      </div>
      <div class="row">
        <div class="field">
          <label class="label mono" for="tag-year">{t("common.year")}</label>
          <input
            id="tag-year"
            class="text"
            type="number"
            min="0"
            max="9999"
            step="1"
            aria-invalid={parsedYear === undefined}
            bind:value={year}
          />
        </div>
        <div class="field">
          <label class="label mono" for="tag-track">
            {t("library.tagTrackNumber")}
          </label>
          <input
            id="tag-track"
            class="text"
            type="number"
            min="0"
            max="9999"
            step="1"
            aria-invalid={parsedTrack === undefined}
            bind:value={trackNumber}
          />
        </div>
      </div>
      <div class="field">
        <label class="label mono" for="tag-genre">
          {t("library.tagGenre")}
        </label>
        <input id="tag-genre" class="text" bind:value={genre} />
      </div>
      <div class="field">
        <label class="label mono" for="tag-comment">
          {t("library.tagComment")}
        </label>
        <textarea id="tag-comment" class="text" bind:value={comment}></textarea>
      </div>
    {/if}
  </div>
  <div class="foot">
    <Button size="sm" variant="ghost" onclick={closeTagEditor}>{t("common.cancel")}</Button>
    <Button
      size="sm"
      variant="primary"
      onclick={() => void save()}
      disabled={loading || saving || invalidNumbers}
    >
      {saving ? t("common.saving") : t("common.save")}
    </Button>
  </div>
</ModalShell>

<style>
  :global(.tag-editor-panel) {
    width: min(520px, calc(100vw - 40px));
    max-height: 80vh;
  }
  .body {
    padding: 18px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .row {
    display: flex;
    gap: 12px;
  }
  .row .field {
    flex: 1;
  }
  .label {
    font-size: 11px;
    color: var(--dim);
    letter-spacing: 0.1em;
  }
  .text {
    background: var(--bg-raise);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
    padding: 8px 10px;
    color: var(--text);
    font-size: 13px;
    width: 100%;
    resize: vertical;
  }
  .loading {
    color: var(--faint);
    font-size: 12px;
  }
  .foot {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding: 0 18px 16px;
  }
</style>
