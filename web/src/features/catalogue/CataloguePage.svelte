<script lang="ts">
  import type { CataloguePageRoute, Page } from "@lib/api/types";
  import SearchPage from "./SearchPage.svelte";
  import AlbumPage from "./AlbumPage.svelte";
  import ArtistPage from "./ArtistPage.svelte";
  import PlaylistPage from "./PlaylistPage.svelte";
  import LikedPage from "./LikedPage.svelte";

  let {
    route,
    onNavigate,
  }: {
    route: CataloguePageRoute;
    onNavigate: (page: Page) => void;
  } = $props();
</script>

{#if route.view === "search"}
  <SearchPage {onNavigate} />
{:else if route.view === "liked"}
  <LikedPage {onNavigate} />
{:else if route.view === "album"}
  {#key route.id}
    <AlbumPage id={route.id} {onNavigate} />
  {/key}
{:else if route.view === "artist"}
  {#key route.id}
    <ArtistPage id={route.id} {onNavigate} />
  {/key}
{:else if route.view === "playlist"}
  {#key route.id}
    <PlaylistPage id={route.id} {onNavigate} />
  {/key}
{/if}
