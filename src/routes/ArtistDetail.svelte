<script lang="ts">
  import { Disc3, UserRound } from "lucide-svelte";
  import AlbumGrid from "../lib/components/library/AlbumGrid.svelte";
  import EmptyState from "../lib/components/common/EmptyState.svelte";
  import Skeleton from "../lib/components/common/Skeleton.svelte";
  import SourceBadge from "../lib/components/common/SourceBadge.svelte";
  import * as api from "../lib/api/library";
  import type { AlbumSummary } from "../lib/api/library";
  import { library } from "../lib/state/library.svelte";
  import { router } from "../lib/state/router.svelte";
  import { openAlbum } from "../lib/utils/navigation";

  let { id }: { id: string } = $props();

  let albums = $state<AlbumSummary[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);

  let artist = $derived(library.artists.find((item) => item.id === id) ?? null);
  let name = $derived(artist?.name ?? albums[0]?.artist ?? "Artiste");
  let albumCount = $derived(artist?.albumCount ?? albums.length);
  let trackCount = $derived(artist?.trackCount ?? albums.reduce((sum, album) => sum + album.trackCount, 0));

  $effect(() => {
    const artistId = id;
    let cancelled = false;

    loading = true;
    error = null;
    albums = [];

    api
      .artistAlbums(artistId)
      .then((result) => {
        if (!cancelled) albums = result;
      })
      .catch((reason: unknown) => {
        if (!cancelled) error = reason instanceof Error ? reason.message : String(reason);
      })
      .finally(() => {
        if (!cancelled) loading = false;
      });

    return () => {
      cancelled = true;
    };
  });

  function initials(value: string): string {
    return value
      .split(/\s+/)
      .filter(Boolean)
      .slice(0, 2)
      .map((part) => part[0]?.toUpperCase() ?? "")
      .join("");
  }
</script>

<div class="page">
  <header class="page-header artist-header">
    <div class="identity">
      <span class="avatar">{initials(name)}</span>
      <div>
        <div class="eyebrow-row">
          <span class="eyebrow">Artiste</span>
          <SourceBadge remote={false} />
        </div>
        <h1>{name}</h1>
        <p>
          {albumCount} album{albumCount > 1 ? "s" : ""} · {trackCount} titre{trackCount > 1 ? "s" : ""}
        </p>
      </div>
    </div>

    <button class="btn" onclick={() => router.go({ name: "artists" })}>
      <UserRound size={15} />
      Tous les artistes
    </button>
  </header>

  {#if error}
    <EmptyState icon={Disc3} title="Albums indisponibles" description={error} />
  {:else if loading}
    <div class="skeleton-grid">
      {#each Array(8) as _, index (index)}
        <div class="skeleton-card">
          <div class="skeleton-cover"><Skeleton height="100%" radius="8px" /></div>
          <Skeleton width="70%" height="13px" />
          <Skeleton width="45%" height="11px" />
        </div>
      {/each}
    </div>
  {:else if albums.length === 0}
    <EmptyState
      icon={Disc3}
      title="Aucun album"
      description="Cet artiste n'a pas encore d'album indexé."
    />
  {:else}
    <AlbumGrid {albums} onopen={openAlbum} />
  {/if}
</div>

<style>
  .artist-header {
    align-items: center;
    padding-top: 18px;
  }

  .identity {
    display: flex;
    align-items: center;
    gap: 18px;
  }

  .avatar {
    display: grid;
    place-items: center;
    width: 86px;
    height: 86px;
    flex-shrink: 0;
    border-radius: 50%;
    background: var(--panel-raised);
    font-size: 24px;
    font-weight: 700;
    letter-spacing: 0.02em;
  }

  .eyebrow-row {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .eyebrow {
    color: var(--muted);
    font-size: 11px;
    font-weight: 650;
    letter-spacing: 0.09em;
    text-transform: uppercase;
  }

  .identity h1 {
    margin: 2px 0 0;
  }

  .identity p {
    margin-top: 4px;
  }

  .skeleton-cover {
    aspect-ratio: 1;
  }
</style>
