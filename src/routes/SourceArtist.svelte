<script lang="ts">
  import { Disc3 } from "lucide-svelte";
  import AlbumGrid from "../lib/components/library/AlbumGrid.svelte";
  import EmptyState from "../lib/components/common/EmptyState.svelte";
  import Skeleton from "../lib/components/common/Skeleton.svelte";
  import SourceBadge from "../lib/components/common/SourceBadge.svelte";
  import * as localApi from "../lib/api/library";
  import * as api from "../lib/api/sources";
  import type { ArtistAlbums } from "../lib/api/sources";
  import { library } from "../lib/state/library.svelte";
  import { router } from "../lib/state/router.svelte";

  let { sourceId, id }: { sourceId: number; id: string } = $props();

  let detail = $state<ArtistAlbums | null>(null);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let generation = 0;

  let source = $derived(library.sources.find((item) => item.id === sourceId) ?? null);

  async function localArtist(server: number, artistId: string): Promise<ArtistAlbums> {
    const albums = await localApi.artistAlbums(artistId);
    return {
      artist: library.artists.find((artist) => artist.id === artistId) ?? {
        id: artistId,
        name: albums[0]?.artist ?? "Artiste",
        albumCount: albums.length,
        trackCount: 0,
        sourceId: server,
        remote: false,
      },
      albums,
    };
  }

  async function load(server: number, artistId: string) {
    const current = ++generation;
    loading = true;
    error = null;

    try {
      const result = source?.kind === "local"
        ? await localArtist(server, artistId)
        : await api.artist(server, artistId);
      if (current !== generation) return;
      detail = result;
    } catch (cause) {
      if (current !== generation) return;
      error = cause instanceof Error ? cause.message : String(cause);
    } finally {
      if (current === generation) loading = false;
    }
  }

  $effect(() => {
    void load(sourceId, id);
  });
</script>

<div class="page">
  <header class="page-header">
    <div>
      <div class="title-line">
        <h1>{detail?.artist.name ?? "Artiste"}</h1>
        <SourceBadge remote={source?.kind === "subsonic"} label={source?.label} />
      </div>
      <p>
        {detail?.albums.length ?? 0} album{(detail?.albums.length ?? 0) > 1 ? "s" : ""}
        {#if source} · {source.label}{/if}
      </p>
    </div>
  </header>

  {#if loading && !detail}
    <div class="skeleton-grid">
      {#each Array(8) as _, index (index)}
        <div class="skeleton-card">
          <Skeleton height="168px" radius="8px" />
          <Skeleton width="70%" height="13px" />
          <Skeleton width="45%" height="11px" />
        </div>
      {/each}
    </div>
  {:else if error}
    <EmptyState icon={Disc3} title="Albums indisponibles" description={error}>
      <button class="btn primary" onclick={() => void load(sourceId, id)}>Réessayer</button>
    </EmptyState>
  {:else if !detail || detail.albums.length === 0}
    <EmptyState
      icon={Disc3}
      title="Aucun album"
      description="Cet artiste n'a pas d'album sur ce serveur."
    />
  {:else}
    <AlbumGrid
      albums={detail.albums}
      onopen={(album) =>
        router.go({ name: "source-album", sourceId, id: album.id })}
    />
  {/if}
</div>

<style>
  .title-line {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
</style>
