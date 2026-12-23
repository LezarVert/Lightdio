<script lang="ts">
  import { Search as SearchIcon } from "lucide-svelte";
  import AlbumCard from "../lib/components/library/AlbumCard.svelte";
  import EmptyState from "../lib/components/common/EmptyState.svelte";
  import Skeleton from "../lib/components/common/Skeleton.svelte";
  import TrackRow from "../lib/components/library/TrackRow.svelte";
  import * as api from "../lib/api/library";
  import type { TrackSummary } from "../lib/api/library";
  import { library } from "../lib/state/library.svelte";
  import { player } from "../lib/state/player.svelte";
  import { normalizeText } from "../lib/utils/format";
  import { openAlbum, openArtist } from "../lib/utils/navigation";
  import { toPlayerTrack } from "../lib/utils/track";

  let { query }: { query: string } = $props();

  let tracks = $state<TrackSummary[]>([]);
  let loading = $state(false);
  let error = $state<string | null>(null);

  let term = $derived(query.trim());
  let needle = $derived(normalizeText(term));

  let albums = $derived(
    needle.length === 0
      ? []
      : library.albums
          .filter(
            (album) =>
              normalizeText(album.title).includes(needle) ||
              (album.artist !== null && normalizeText(album.artist).includes(needle)),
          )
          .slice(0, 12),
  );

  let artists = $derived(
    needle.length === 0
      ? []
      : library.artists.filter((artist) => normalizeText(artist.name).includes(needle)).slice(0, 8),
  );

  $effect(() => {
    const value = term;
    let cancelled = false;

    if (value.length === 0) {
      tracks = [];
      loading = false;
      error = null;
      return;
    }

    loading = true;
    error = null;

    api
      .search(value, 100)
      .then((result) => {
        if (!cancelled) tracks = result;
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

  function play(index: number) {
    if (tracks.length === 0) return;
    void player.playQueue(tracks.map(toPlayerTrack), index);
  }
</script>

<div class="page">
  <div class="page-scroll">
    {#if term.length === 0}
      <EmptyState
        icon={SearchIcon}
        title="Rechercher dans votre bibliothèque"
        description="Tapez un titre, un artiste ou un album. Astuce : Ctrl+K depuis n'importe quel écran."
      />
    {:else}
      <header class="search-header">
        <h1>Recherche</h1>
        <p>Résultats pour « {term} »</p>
      </header>

      {#if error}
        <p class="error-inline">{error}</p>
      {/if}

      {#if artists.length > 0}
        <section>
          <h2>Artistes</h2>
          <div class="artist-row">
            {#each artists as artist (`${artist.sourceId ?? "local"}:${artist.id}`)}
              <button class="artist" onclick={() => openArtist(artist)}>
                <span class="artist-avatar">{artist.name.slice(0, 1).toUpperCase()}</span>
                <span class="artist-name">{artist.name}</span>
                <span class="artist-meta">{artist.albumCount} albums</span>
              </button>
            {/each}
          </div>
        </section>
      {/if}

      {#if albums.length > 0}
        <section>
          <h2>Albums</h2>
          <div class="album-grid">
            {#each albums as album (`${album.sourceId ?? "local"}:${album.id}`)}
              <AlbumCard {album} onopen={openAlbum} />
            {/each}
          </div>
        </section>
      {/if}

      <section>
        <h2>Titres {#if tracks.length > 0}<span class="count">{tracks.length}</span>{/if}</h2>
        {#if loading}
          <div class="track-skeletons">
            {#each Array(8) as _, index (index)}
              <Skeleton height="34px" />
            {/each}
          </div>
        {:else if tracks.length === 0}
          <p class="muted no-result">Aucun titre ne correspond à cette recherche.</p>
        {:else}
          {#each tracks as track, index (`${track.sourceId ?? "local"}:${track.id}`)}
            <TrackRow {track} {index} onplay={play} />
          {/each}
        {/if}
      </section>
    {/if}
  </div>
</div>

<style>
  .search-header {
    padding: 10px 0 14px;
  }

  h1 {
    margin: 0;
    font-size: 26px;
    font-weight: 700;
    letter-spacing: -0.03em;
  }

  .search-header p {
    margin: 4px 0 0;
    color: var(--muted);
    font-size: 13px;
  }

  section {
    margin-bottom: 26px;
  }

  h2 {
    margin: 0 0 10px;
    font-size: 15px;
    font-weight: 650;
    letter-spacing: -0.01em;
  }

  .artist-row {
    display: flex;
    gap: 10px;
    overflow-x: auto;
    padding-bottom: 4px;
  }

  .artist {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 3px;
    min-width: 168px;
    padding: 12px;
    border-radius: 10px;
    background: var(--panel);
    border: 1px solid var(--border);
    text-align: left;
  }

  .artist:hover {
    background: var(--panel-raised);
  }

  .artist-avatar {
    display: grid;
    place-items: center;
    width: 42px;
    height: 42px;
    margin-bottom: 4px;
    border-radius: 50%;
    background: var(--panel-raised);
    font-size: 14px;
    font-weight: 650;
  }

  .artist-name {
    font-size: 13px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 100%;
  }

  .artist-meta {
    color: var(--muted);
    font-size: 12px;
  }

  .album-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(160px, 1fr));
    gap: 14px;
  }

  .track-skeletons {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .no-result {
    padding: 12px;
    font-size: 13px;
  }

  .count {
    margin-left: 6px;
    color: var(--muted);
    font-size: 12px;
    font-weight: 500;
  }
</style>
