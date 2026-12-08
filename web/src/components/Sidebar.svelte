<script lang="ts">
  import { fly, fade } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import {
    SlidersHorizontal as SettingsIcon,
    Disc3,
    Library,
    Music2,
    Plus,
    Compass,
    Heart,
    ChevronUp,
    LogIn,
    LogOut,
    UserRound,
    Import,
  } from "lucide-svelte";
  import { Blobatar } from "@blobatar/svelte";
  import { blobSrc } from "../lib/util/format";
  import { avatarProps, avatarRevision } from "@lib/media/blobatar.svelte";
  import { t } from "@lib/i18n";
  import { getErrorMessage } from "@lib/util/errors";
  import { getPlaylistCovers, markCoverFailed } from "@state/playlists.svelte";
  import { getCurrentSettings } from "@state/settings.svelte";
  import { getSyncStatus, refreshSyncStatus, setSyncStatus } from "@state/sync.svelte";
  import { vynl } from "@lib/api/vynl";
  import { toasts } from "@lib/ui/notch";
  import { resolveDisplayName } from "@lib/app/nickname.svelte";
  import { useDragList } from "@lib/ui/drag-list.svelte";
  import { getLikedTracks } from "@state/taste.svelte";
  import type { Page, PlaylistMeta } from "@lib/api/types";

  let {
    page,
    sidebarOpen,
    playlists,
    selectedId,
    onLibrary,
    onCatalogue,
    onPlayer,
    onSettings,
    onAccount,
    onNewPlaylist,
    onMoveToVynl,
    onOpenPlaylist,
    onShowCtx,
    onShowRailCtx,
    onReorderPlaylists,
    onOpenLikedSongs,
  }: {
    page: Page;
    sidebarOpen: boolean;
    playlists: PlaylistMeta[];
    selectedId: string | null;
    onLibrary: () => void;
    onCatalogue: () => void;
    onPlayer: () => void;
    onSettings: () => void;
    onAccount: () => void;
    onNewPlaylist: () => void;
    onMoveToVynl: () => void;
    onOpenPlaylist: (id: string) => void;
    onShowCtx: (e: MouseEvent, id: string, name: string) => void;
    onShowRailCtx: (e: MouseEvent) => void;
    onReorderPlaylists: (fromId: string, toId: string) => void;
    onOpenLikedSongs: () => void;
  } = $props();

  let railSnapshot: typeof playlists | undefined = $state(undefined);
  const railList = $derived(railSnapshot ?? playlists);
  const { drag, start, shouldSkipClick } = useDragList({
    pathAt: (_section, idx) => railList[idx]?.id,
    onReorder: (fromId, toId) => onReorderPlaylists(fromId, toId),
    rowSelector: () => ".rail-item[data-playlist]",
  });

  $effect(() => {
    if (!drag.dragging && railSnapshot) {
      railSnapshot = undefined;
    }
  });

  const likedTracks = $derived(getLikedTracks());
  const catalogueActive = $derived(
    page === "catalogue" || (page.startsWith("catalogue:") && page !== "catalogue:liked"),
  );

  const session = $derived(getSyncStatus());
  const displayName = $derived(resolveDisplayName(getCurrentSettings().displayName));
  const avatar = $derived.by(() => {
    void avatarRevision();
    const avatarSeed =
      session.signedIn && session.email
        ? session.email
        : resolveDisplayName(getCurrentSettings().displayName);
    return avatarProps(avatarSeed || "vynl", 32);
  });

  let accountMenuOpen = $state(false);
  let accountMenuLeft = $state(0);
  let accountMenuBottom = $state(0);
  let accountWrap: HTMLDivElement | undefined = $state();
  let accountButton: HTMLButtonElement | undefined = $state();

  function toggleAccountMenu(event: MouseEvent): void {
    event.stopPropagation();
    const next = !accountMenuOpen;
    accountMenuOpen = next;
    if (!next) return;
    const rect = accountButton?.getBoundingClientRect();
    if (rect) {
      const width = 220;
      const margin = 12;
      const left = sidebarOpen
        ? rect.left + margin
        : Math.min(rect.right + margin, window.innerWidth - width - margin);
      accountMenuLeft = left;
      accountMenuBottom = Math.max(4, window.innerHeight - rect.bottom - 8);
    }
    void refreshSyncStatus().catch(() => {});
  }

  $effect(() => {
    if (!accountMenuOpen) return;
    const focusFirst = (): void => {
      accountWrap?.querySelector<HTMLButtonElement>('[role="menuitem"]')?.focus();
    };
    const onKey = (e: KeyboardEvent): void => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        accountMenuOpen = false;
        accountButton?.focus();
        return;
      }
      const items = accountWrap?.querySelectorAll<HTMLButtonElement>('[role="menuitem"]');
      if (!items || items.length === 0) return;
      const list = Array.from(items);
      const active = document.activeElement as HTMLButtonElement | null;
      const index = active ? list.indexOf(active) : -1;
      if (e.key === "ArrowDown" || e.key === "ArrowUp" || e.key === "Tab") {
        e.preventDefault();
        e.stopPropagation();
        const delta = e.key === "Tab" ? (e.shiftKey ? -1 : 1) : e.key === "ArrowDown" ? 1 : -1;
        const nextIndex =
          index < 0
            ? delta > 0
              ? 0
              : list.length - 1
            : (index + delta + list.length) % list.length;
        list[nextIndex]?.focus();
      }
    };
    window.addEventListener("keydown", onKey, { capture: true });
    const frame = requestAnimationFrame(focusFirst);
    return () => {
      window.removeEventListener("keydown", onKey, { capture: true });
      cancelAnimationFrame(frame);
    };
  });

  function closeAccountMenu(event: MouseEvent): void {
    if (!accountMenuOpen) return;
    const target = event.target;
    if (accountWrap && target instanceof Node && accountWrap.contains(target)) {
      return;
    }
    accountMenuOpen = false;
  }

  function openAccountModal(): void {
    accountMenuOpen = false;
    onAccount();
  }

  function openAccountSettings(): void {
    accountMenuOpen = false;
    onSettings();
  }

  async function signOutSync(): Promise<void> {
    accountMenuOpen = false;
    try {
      await vynl.syncSignOut();
      setSyncStatus({
        signedIn: false,
        email: null,
        userId: null,
        lastSyncedAt: null,
        lastError: null,
        pending: false,
      });
      toasts.success(t("account.signedOut"), 4000);
    } catch (e) {
      toasts.error(
        t("account.signOutFailed", {
          error: getErrorMessage(e, ""),
        }),
        6000,
      );
    }
  }

  function onRailPointerDown(e: PointerEvent, idx: number): void {
    const p = playlists[idx];
    if (p) {
      railSnapshot = playlists.slice();
      start(e, { idx, path: p.id });
    }
  }
</script>

<svelte:window onclick={closeAccountMenu} />

<nav class="sidebar" class:collapsed={!sidebarOpen} aria-label={t("nav.mainNavigation")}>
  <div class="nav-group">
    <button class="nav-link" class:active={page === "library"} onclick={onLibrary}>
      <span class="nav-icon"><Library size={15} stroke-width={1.5} /></span>
      <span class="nav-label">{t("common.library")}</span>
    </button>
    <button class="nav-link" class:active={catalogueActive} onclick={onCatalogue}>
      <span class="nav-icon"><Compass size={15} stroke-width={1.5} /></span>
      <span class="nav-label">{t("common.browse")}</span>
    </button>
    <button class="nav-link" class:active={page === "player"} onclick={onPlayer}>
      <span class="nav-icon"><Music2 size={15} stroke-width={1.5} /></span>
      <span class="nav-label">{t("nav.nowPlaying")}</span>
    </button>
  </div>

  <div class="rail-section">
    <div class="rail-head">
      {#if sidebarOpen}
        <span class="rail-title">{t("common.playlists")}</span>
      {/if}
      <div class="rail-actions">
        <button
          class="icon-btn small"
          onclick={onMoveToVynl}
          aria-label={t("common.moveToVynl")}
          title={t("common.moveToVynl")}
        >
          <Import size={14} stroke-width={1.5} />
        </button>
        <button
          class="icon-btn small"
          onclick={onNewPlaylist}
          aria-label={t("common.newPlaylistTitle")}
          title={t("common.newPlaylistTitle")}
        >
          <Plus size={14} stroke-width={1.5} />
        </button>
      </div>
    </div>

    <div class="rail" role="list" oncontextmenu={onShowRailCtx} bind:this={drag.rowsEl}>
      {#if likedTracks.length > 0 || page === "catalogue:liked"}
        <button
          class="rail-item rail-liked"
          class:active={page === "catalogue:liked"}
          onclick={onOpenLikedSongs}
          aria-label={sidebarOpen ? undefined : t("catalogue.likedSongs")}
          title={sidebarOpen ? undefined : t("catalogue.likedSongs")}
        >
          <div class="rail-cover liked-cover">
            <Heart size={15} stroke-width={1.8} fill="currentColor" />
          </div>
          {#if sidebarOpen}
            <span class="rail-meta">
              <span class="rail-name">{t("catalogue.likedSongs")}</span>
              <span class="rail-desc">
                {likedTracks.length}
                {likedTracks.length === 1 ? t("library.song") : t("common.songs")}
              </span>
            </span>
          {/if}
        </button>
      {/if}

      {#each railList as p, i (p.id)}
        {@const covers = getPlaylistCovers(p.id).slice(0, 4)}
        <button
          class="rail-item"
          data-playlist={p.id}
          class:active={page === "playlist" && selectedId === p.id}
          class:dragging={drag.dragging && drag.grabIdx === i}
          class:drag-over={drag.dragging && drag.overIdx === i && drag.grabIdx !== i}
          onclick={() => {
            if (shouldSkipClick()) return;
            onOpenPlaylist(p.id);
          }}
          onpointerdown={(e) => onRailPointerDown(e, i)}
          oncontextmenu={(e) => onShowCtx(e, p.id, p.name)}
          aria-label={sidebarOpen ? undefined : p.name}
          title={sidebarOpen ? undefined : p.name}
        >
          {#if covers.length >= 4}
            <div class="rail-cover-grid">
              {#each covers.slice(0, 4) as c}
                <img
                  class="rail-cover-tile"
                  use:blobSrc={c}
                  alt=""
                  loading="lazy"
                  draggable="false"
                  onerror={() => markCoverFailed(c)}
                />
              {/each}
            </div>
          {:else if covers.length > 0}
            <img
              class="rail-cover"
              use:blobSrc={covers[0]}
              alt=""
              loading="lazy"
              draggable="false"
              onerror={() => markCoverFailed(covers[0])}
            />
          {:else}
            <div class="rail-cover placeholder">
              <Disc3 size={16} stroke-width={1.25} />
            </div>
          {/if}

          {#if sidebarOpen}
            <span class="rail-meta">
              <span class="rail-name">{p.name}</span>
              <span class="rail-desc">
                {p.trackCount}
                {p.trackCount === 1 ? t("library.song") : t("common.songs")}
              </span>
            </span>
          {/if}
        </button>
      {/each}

      {#if playlists.length === 0 && sidebarOpen}
        <button class="rail-empty" onclick={onNewPlaylist}>
          <span class="rail-empty-icon"><Plus size={15} stroke-width={1.5} /></span>
          <span>{t("common.noPlaylistsYet")}</span>
        </button>
      {/if}
    </div>
  </div>

  <div class="sidebar-foot">
    <div class="account-wrap" bind:this={accountWrap}>
      {#if accountMenuOpen}
        <div
          class="account-menu"
          style:left={`${accountMenuLeft}px`}
          style:bottom={`${accountMenuBottom}px`}
          role="menu"
          in:fly={{ y: 6, duration: 140, easing: cubicOut }}
          out:fade={{ duration: 90 }}
        >
          <div class="account-menu-head">
            <span class="menu-avatar">
              <Blobatar {...avatar} class="avatar-blob" />
            </span>
            <div class="menu-head-text">
              <span class="menu-name">{displayName}</span>
              <span class="menu-sub">
                {session.signedIn ? session.email : t("account.notSignedIn")}
              </span>
            </div>
          </div>

          <div class="account-menu-body">
            <button class="menu-item" role="menuitem" onclick={openAccountModal}>
              {#if session.signedIn}
                <UserRound size={14} stroke-width={1.5} />
                <span>{t("common.account")}</span>
              {:else}
                <LogIn size={14} stroke-width={1.5} />
                <span>{t("account.signIn")}</span>
              {/if}
            </button>
            <button class="menu-item" role="menuitem" onclick={openAccountSettings}>
              <SettingsIcon size={14} stroke-width={1.5} />
              <span>{t("common.settings")}</span>
            </button>
            {#if session.signedIn}
              <button class="menu-item danger" role="menuitem" onclick={() => void signOutSync()}>
                <LogOut size={14} stroke-width={1.5} />
                <span>{t("account.signOut")}</span>
              </button>
            {/if}
          </div>
        </div>
      {/if}

      <button
        class="account-btn"
        class:open={accountMenuOpen}
        bind:this={accountButton}
        onclick={toggleAccountMenu}
        aria-label={session.signedIn
          ? `${t("account.signedInAs")} ${session.email ?? ""}`
          : t("account.signIn")}
        aria-haspopup="menu"
        aria-expanded={accountMenuOpen}
        title={sidebarOpen ? undefined : displayName}
      >
        <span class="avatar">
          <Blobatar {...avatar} class="avatar-blob" />
        </span>
        {#if sidebarOpen}
          <span class="account-meta">
            <span class="account-name">{displayName}</span>
            <span class="account-sub">
              {session.signedIn ? session.email : t("account.notSignedIn")}
            </span>
          </span>
          <span class="account-chevron" class:open={accountMenuOpen}>
            <ChevronUp size={14} stroke-width={1.5} />
          </span>
        {/if}
      </button>
    </div>
  </div>
</nav>

<style>
  .sidebar {
    --cover: 44px;
    --icon: 18px;
    --pad: 6px;
    --collapsed-w: 60px;
    --axis: calc(var(--collapsed-w) / 2);
    --nav-pad-x: calc(var(--axis) - var(--pad) - var(--icon) / 2);
    --rail-pad-x: calc(var(--axis) - var(--pad) - var(--cover) / 2);

    width: 250px;
    flex-shrink: 0;
    padding: 14px var(--pad) 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    transition: width 0.22s ease;
    background: none;
    border-right: 1px solid var(--line);
    position: relative;
    overflow: hidden;
  }

  .sidebar.collapsed {
    width: var(--collapsed-w);
    padding-inline: 4px;
  }

  .sidebar.collapsed .nav-label {
    display: none;
  }

  .sidebar.collapsed .nav-link {
    width: calc(var(--icon) + var(--nav-pad-x) * 2);
    margin-inline: auto;
  }

  .sidebar .icon-btn.small {
    width: 26px;
    height: 26px;
    border-radius: var(--radius-sm);
  }

  .nav-group {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 2px 0 6px;
    border-bottom: 1px solid var(--line);
  }

  .nav-link {
    position: relative;
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 9px var(--nav-pad-x);
    border-radius: var(--radius-sm);
    color: var(--dim);
    text-align: left;
    transition:
      color 0.15s,
      background 0.15s;
  }

  .nav-link:hover {
    color: var(--text);
    background: var(--bg-raise);
  }

  .nav-link.active {
    color: var(--text);
    background: var(--accent-soft);
  }

  .nav-icon {
    display: flex;
    align-items: center;
    justify-content: center;
    width: var(--icon);
    flex-shrink: 0;
  }

  .nav-label {
    flex: 1;
    min-width: 0;
    font-size: 11px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .rail-section {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .rail-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 6px 2px;
    min-height: 24px;
  }

  .sidebar.collapsed .rail-head {
    display: none;
  }

  .rail-title {
    font-size: 9.5px;
    letter-spacing: 0.18em;
    color: var(--faint);
    text-transform: uppercase;
  }

  .rail-actions {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .rail {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: none;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 0 2px;
  }

  .rail::-webkit-scrollbar {
    width: 0;
    height: 0;
  }

  .rail-item {
    position: relative;
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 4px 6px;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: inherit;
    text-align: left;
    cursor: pointer;
    flex-shrink: 0;
    transition:
      background 0.15s,
      color 0.15s;
    user-select: none;
  }

  .rail-item:hover {
    background: var(--bg-raise);
  }

  .rail-item.active {
    background: var(--accent-soft);
  }

  .rail-item.dragging {
    opacity: 0.35;
  }

  .rail-item.drag-over {
    background: transparent;
  }

  .rail-item.drag-over::before {
    content: "";
    position: absolute;
    top: -1px;
    left: 6px;
    right: 6px;
    height: 2px;
    background: var(--line-strong);
    border-radius: 1px;
  }

  .rail-cover {
    width: var(--cover);
    height: var(--cover);
    border-radius: var(--radius-sm);
    object-fit: cover;
    flex-shrink: 0;
    background: var(--bg-raise);
  }

  .rail-cover.placeholder,
  .liked-cover {
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--bg-raise);
    border: 1px solid var(--line);
    color: var(--muted);
  }

  .liked-cover {
    color: var(--accent);
  }

  .rail-cover-grid {
    width: var(--cover);
    height: var(--cover);
    flex-shrink: 0;
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 1px;
    border-radius: var(--radius-sm);
    overflow: hidden;
    background: var(--bg-raise);
  }

  .rail-cover-tile {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
    background: var(--bg-raise);
  }

  .rail-meta {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .rail-name {
    font-size: 13px;
    font-weight: 500;
    line-height: 1.25;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .rail-desc {
    font-size: 10px;
    line-height: 1.2;
    color: var(--faint);
    letter-spacing: 0.02em;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .rail-empty {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 10px 8px;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--faint);
    font-size: 11px;
    text-align: left;
    cursor: pointer;
    transition:
      background 0.15s,
      color 0.15s;
  }

  .rail-empty:hover {
    background: var(--bg-raise);
    color: var(--dim);
  }

  .rail-empty-icon {
    display: flex;
    align-items: center;
    justify-content: center;
    color: inherit;
    flex-shrink: 0;
  }

  .sidebar.collapsed .rail {
    padding: 0;
  }

  .sidebar.collapsed .rail-item {
    justify-content: center;
    width: calc(var(--collapsed-w) - 8px);
    aspect-ratio: 1;
    padding: 0;
    gap: 0;
    margin-inline: auto;
    flex-shrink: 0;
  }

  .sidebar.collapsed .rail-empty {
    display: none;
  }

  .sidebar-foot {
    margin-top: auto;
    padding-top: 8px;
    border-top: 1px solid var(--line);
  }

  .account-wrap {
    position: relative;
  }

  .account-btn {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 6px;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--dim);
    text-align: left;
    cursor: pointer;
    transition:
      background 0.15s,
      color 0.15s;
  }

  .account-btn:hover,
  .account-btn.open {
    background: var(--bg-raise);
    color: var(--text);
  }

  .sidebar.collapsed .account-btn {
    justify-content: center;
    width: calc(var(--collapsed-w) - 8px);
    aspect-ratio: 1;
    padding: 0;
    margin-inline: auto;
  }

  .avatar {
    position: relative;
    width: 34px;
    height: 34px;
    flex-shrink: 0;
    border-radius: 50%;
  }

  .avatar :global(svg) {
    display: block;
    width: 100%;
    height: 100%;
    border-radius: 50%;
    transform: scale(1.35) translateY(1px);
    user-select: none;
  }

  .account-meta {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .account-name {
    font-size: 12.5px;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .account-sub {
    font-size: 10px;
    color: var(--faint);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .account-chevron {
    display: flex;
    flex-shrink: 0;
    color: var(--faint);
    transition: transform 0.15s;
  }

  .account-chevron.open {
    transform: rotate(180deg);
  }

  .account-menu {
    position: fixed;
    z-index: var(--z-flyout);
    width: 220px;
    display: flex;
    flex-direction: column;
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
    background: var(--surface);
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.35);
    overflow: hidden;
  }

  .account-menu-head {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px;
    border-bottom: 1px solid var(--line);
    background: var(--bg-raise);
  }

  .menu-avatar {
    position: relative;
    display: block;
    width: 36px;
    height: 36px;
    flex-shrink: 0;
    border-radius: 50%;
  }

  .menu-avatar :global(svg) {
    display: block;
    width: 100%;
    height: 100%;
    border-radius: 50%;
    transform: scale(1.3);
    user-select: none;
  }

  .menu-head-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    flex: 1;
  }

  .menu-name {
    font-size: 13px;
    font-weight: 600;
    line-height: 1.2;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--text);
  }

  .menu-sub {
    font-size: 10px;
    color: var(--faint);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .account-menu-body {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 6px;
  }

  .menu-item {
    display: flex;
    align-items: center;
    gap: 9px;
    width: 100%;
    padding: 8px 10px;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--dim);
    font-size: 12.5px;
    text-align: left;
    cursor: pointer;
    transition:
      background 0.12s,
      color 0.12s;
  }

  .menu-item:hover {
    background: var(--bg-raise);
    color: var(--text);
  }

  .menu-item.danger {
    color: var(--red);
  }

  .menu-item.danger:hover {
    background: color-mix(in srgb, var(--red) 10%, transparent);
    color: var(--red);
  }

  @container player (max-width: 620px) {
    .sidebar {
      --cover: 36px;
      --pad: 4px;
      --collapsed-w: 50px;
      width: 200px;
    }

    .sidebar.collapsed {
      width: var(--collapsed-w);
    }
  }

  @container player (max-width: 420px) {
    .sidebar {
      --cover: 32px;
      --pad: 4px;
      --collapsed-w: 44px;
      width: 180px;
      padding-top: 10px;
      padding-bottom: 8px;
    }

    .sidebar.collapsed {
      width: var(--collapsed-w);
    }

    .nav-link {
      padding-block: 7px;
      gap: 8px;
    }

    .nav-label {
      font-size: 10px;
    }
  }
</style>
