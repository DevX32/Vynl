<script lang="ts">
  import { ChevronLeft, Disc3 } from "lucide-svelte";
  import type { Collection } from "@lib/api/types";
  import { t } from "@lib/i18n";
  import Button from "@components/Button.svelte";
  import SegmentedTabs from "@components/SegmentedTabs.svelte";
  import ExistingPlaylistPane from "./ExistingPlaylistPane.svelte";
  import { trackLabel, type DestTab } from "./model";

  type Playlist = { id: string; name: string; trackCount: number };

  let {
    collection,
    playlists,
    busy,
    tab = $bindable<DestTab>("new"),
    query = $bindable(""),
    newName = $bindable(""),
    coverFailed = $bindable(false),
    onImport,
    onBack,
    onClose,
  }: {
    collection: Collection;
    playlists: Playlist[];
    busy: boolean;
    tab: DestTab;
    query: string;
    newName: string;
    coverFailed?: boolean;
    onImport: (playlistId: string | null, playlistName: string | null) => void;
    onBack: () => void;
    onClose: () => void;
  } = $props();

  const suggestedName = $derived(collection.title ?? "");
  const canCreate = $derived(newName.trim().length > 0);
  const tracksLabel = $derived(trackLabel(collection.tracks.length));

  function submitCreate(): void {
    const name = newName.trim();
    if (!name || busy) return;
    onImport(null, name);
  }
</script>

<div class="dest">
  <div class="brief">
    {#if collection.cover && !coverFailed}
      <img
        class="brief-cover"
        src={collection.cover}
        alt=""
        referrerpolicy="no-referrer"
        loading="lazy"
        onerror={() => (coverFailed = true)}
      />
    {:else}
      <div class="brief-cover placeholder">
        <Disc3 size={18} stroke-width={1.5} />
      </div>
    {/if}
    <div class="brief-meta">
      <span class="brief-title display">{collection.title}</span>
      <span class="brief-sub mono">
        {collection.tracks.length}
        {tracksLabel}
        {#if collection.owner}
          Γîü {collection.owner}
        {/if}
      </span>
    </div>
  </div>

  <SegmentedTabs
    class="dest-tabs"
    ariaLabel={t("moveToVynl.destination")}
    value={tab}
    tabs={[
      { value: "new", label: t("common.newPlaylist") },
      { value: "existing", label: t("moveToVynl.existingPlaylist") },
    ]}
    onchange={(v) => (tab = v as DestTab)}
  />

  {#if tab === "new"}
    <div class="pane new-pane">
      <label class="field-label mono" for="moveToVynl-name">
        {t("common.playlistName")}
      </label>
      <input
        id="moveToVynl-name"
        class="name-input"
        type="text"
        bind:value={newName}
        placeholder={t("common.playlistName")}
        spellcheck={false}
        autocomplete="off"
        autocapitalize="off"
        onkeydown={(e) => {
          if (e.key === "Enter") submitCreate();
        }}
      />
      <Button variant="primary" class="wide" disabled={!canCreate || busy} onclick={submitCreate}>
        <span>
          {t("moveToVynl.createAndAdd")}
        </span>
      </Button>
    </div>
  {:else}
    <ExistingPlaylistPane
      {playlists}
      {suggestedName}
      {busy}
      bind:query
      onPick={(id) => onImport(id, null)}
    />
  {/if}

  <footer class="foot dest-foot">
    <Button variant="ghost" onclick={onBack}>
      <ChevronLeft size={13} stroke-width={2} />
      <span>{t("common.back")}</span>
    </Button>
    <Button variant="ghost" onclick={onClose}>
      {t("common.cancel")}
    </Button>
  </footer>
</div>

<style>
  .dest {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  .brief {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 14px 16px 6px;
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

  .brief-meta {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
  }

  .brief-title {
    font-size: 13px;
    font-weight: 600;
    line-height: 1.35;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .brief-sub {
    font-size: 10.5px;
    color: var(--faint);
    letter-spacing: 0.02em;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .dest :global(.dest-tabs) {
    margin: 10px 16px 0;
  }

  .pane {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px 16px 16px;
    min-height: 0;
  }

  .new-pane {
    padding-top: 14px;
  }

  .field-label {
    font-size: 10px;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--faint);
  }

  .name-input {
    height: 36px;
    padding: 0 12px;
    border-radius: var(--radius-sm);
    background: var(--bg-raise);
    border: 1px solid var(--line-strong);
    outline: none;
    font-size: 12.5px;
    color: var(--text);
    transition: border-color 0.15s;
  }

  .name-input:focus {
    border-color: color-mix(in srgb, var(--accent) 45%, transparent);
  }

  .name-input::placeholder {
    color: var(--faint);
  }

  .foot {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding: 10px 16px 14px;
    border-top: 1px solid var(--line);
    flex-shrink: 0;
  }

  .dest-foot {
    justify-content: space-between;
  }

  :global(.btn.wide) {
    width: 100%;
  }
</style>
