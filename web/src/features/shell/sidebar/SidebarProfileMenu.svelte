<script lang="ts">
  import { ChevronUp } from "lucide-svelte";
  import { Blobatar } from "@blobatar/svelte";
  import { avatarProps, avatarRevision } from "@lib/media/blobatar.svelte";
  import { t } from "@lib/i18n";
  import { getCurrentSettings } from "@state/settings.svelte";
  import { resolveDisplayName } from "@lib/app/nickname.svelte";
  import SidebarAccountMenu from "./SidebarAccountMenu.svelte";

  let {
    sidebarOpen,
    onSettings,
    onProfile,
  }: {
    sidebarOpen: boolean;
    onSettings: () => void;
    onProfile: () => void;
  } = $props();

  const displayName = $derived(resolveDisplayName(getCurrentSettings().displayName));
  const avatar = $derived.by(() => {
    void avatarRevision();
    const seed = resolveDisplayName(getCurrentSettings().displayName);
    return avatarProps(seed || "vynl", 32);
  });

  let profileMenuOpen = $state(false);
  let profileMenuLeft = $state(0);
  let profileMenuBottom = $state(0);
  let profileWrap: HTMLDivElement | undefined = $state();
  let profileButton: HTMLButtonElement | undefined = $state();

  function toggleAccountMenu(event: MouseEvent): void {
    event.stopPropagation();
    const next = !profileMenuOpen;
    profileMenuOpen = next;
    if (!next) return;
    const rect = profileButton?.getBoundingClientRect();
    if (rect) {
      const width = 220;
      const margin = 12;
      const left = sidebarOpen
        ? rect.left + margin
        : Math.min(rect.right + margin, window.innerWidth - width - margin);
      profileMenuLeft = left;
      profileMenuBottom = Math.max(4, window.innerHeight - rect.bottom - 8);
    }
  }

  $effect(() => {
    if (!profileMenuOpen) return;
    const focusFirst = (): void => {
      profileWrap?.querySelector<HTMLButtonElement>('[role="menuitem"]')?.focus();
    };
    const onKey = (e: KeyboardEvent): void => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        profileMenuOpen = false;
        profileButton?.focus();
        return;
      }
      const items = profileWrap?.querySelectorAll<HTMLButtonElement>('[role="menuitem"]');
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
    if (!profileMenuOpen) return;
    const target = event.target;
    if (profileWrap && target instanceof Node && profileWrap.contains(target)) {
      return;
    }
    profileMenuOpen = false;
  }

  function openProfileModal(): void {
    profileMenuOpen = false;
    onProfile();
  }

  function openAccountSettings(): void {
    profileMenuOpen = false;
    onSettings();
  }
</script>

<svelte:window onclick={closeAccountMenu} />

<div class="sidebar-foot">
  <div class="profile-wrap" bind:this={profileWrap}>
    {#if profileMenuOpen}
      <SidebarAccountMenu
        {avatar}
        {displayName}
        left={profileMenuLeft}
        bottom={profileMenuBottom}
        onOpenProfile={openProfileModal}
        onOpenSettings={openAccountSettings}
      />
    {/if}

    <button
      class="profile-btn"
      class:open={profileMenuOpen}
      bind:this={profileButton}
      onclick={toggleAccountMenu}
      aria-label={t("settings.groupProfile")}
      aria-haspopup="menu"
      aria-expanded={profileMenuOpen}
      title={sidebarOpen ? undefined : displayName}
    >
      <span class="avatar">
        <Blobatar {...avatar} class="avatar-blob" />
      </span>
      {#if sidebarOpen}
        <span class="profile-meta">
          <span class="profile-name">{displayName}</span>
          <span class="profile-sub">
            {t("settings.groupProfile")}
          </span>
        </span>
        <span class="profile-chevron" class:open={profileMenuOpen}>
          <ChevronUp size={14} stroke-width={1.5} />
        </span>
      {/if}
    </button>
  </div>
</div>

<style>
  .sidebar-foot {
    margin-top: auto;
    padding-top: 8px;
    border-top: 1px solid var(--line);
  }

  .profile-wrap {
    position: relative;
  }

  .profile-btn {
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

  .profile-btn:hover,
  .profile-btn.open {
    background: var(--bg-raise);
    color: var(--text);
  }

  :global(.sidebar.collapsed) .profile-btn {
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

  .profile-meta {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .profile-name {
    font-size: 12.5px;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .profile-sub {
    font-size: 10px;
    color: var(--faint);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .profile-chevron {
    display: flex;
    flex-shrink: 0;
    color: var(--faint);
    transition: transform 0.15s;
  }

  .profile-chevron.open {
    transform: rotate(180deg);
  }
</style>
