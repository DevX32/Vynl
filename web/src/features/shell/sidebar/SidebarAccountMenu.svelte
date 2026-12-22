<script lang="ts">
  import { fly, fade } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { SlidersHorizontal as SettingsIcon, UserRound } from "lucide-svelte";
  import { Blobatar } from "@blobatar/svelte";
  import { t } from "@lib/i18n";
  import type { avatarProps } from "@lib/media/blobatar.svelte";

  type AvatarProps = ReturnType<typeof avatarProps>;

  let {
    avatar,
    displayName,
    left,
    bottom,
    onOpenProfile,
    onOpenSettings,
  }: {
    avatar: AvatarProps;
    displayName: string;
    left: number;
    bottom: number;
    onOpenProfile: () => void;
    onOpenSettings: () => void;
  } = $props();
</script>

<div
  class="profile-menu"
  style:left={`${left}px`}
  style:bottom={`${bottom}px`}
  role="menu"
  in:fly={{ y: 6, duration: 140, easing: cubicOut }}
  out:fade={{ duration: 90 }}
>
  <div class="profile-menu-head">
    <span class="menu-avatar">
      <Blobatar {...avatar} class="avatar-blob" />
    </span>
    <div class="menu-head-text">
      <span class="menu-name">{displayName}</span>
      <span class="menu-sub">{t("settings.groupProfile")}</span>
    </div>
  </div>

  <div class="profile-menu-body">
    <button class="menu-item" role="menuitem" onclick={onOpenProfile}>
      <UserRound size={14} stroke-width={1.5} />
      <span>{t("settings.groupProfile")}</span>
    </button>
    <button class="menu-item" role="menuitem" onclick={onOpenSettings}>
      <SettingsIcon size={14} stroke-width={1.5} />
      <span>{t("common.settings")}</span>
    </button>
  </div>
</div>

<style>
  .profile-menu {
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

  .profile-menu-head {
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

  .profile-menu-body {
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
</style>
