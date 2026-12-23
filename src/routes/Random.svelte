<script lang="ts">
  import { onMount } from "svelte";
  import { ListPlus, Play, RefreshCw, Shuffle, Sparkles } from "lucide-svelte";
  import AlbumCard from "../lib/components/library/AlbumCard.svelte";
  import TrackRow from "../lib/components/library/TrackRow.svelte";
  import Skeleton from "../lib/components/common/Skeleton.svelte";
  import * as api from "../lib/api/library";
  import type { AlbumSummary, GenreSummary, TrackSummary } from "../lib/api/library";
  import { library } from "../lib/state/library.svelte";
  import { player } from "../lib/state/player.svelte";
  import { openAlbum } from "../lib/utils/navigation";
  import { toPlayerTrack } from "../lib/utils/track";

  const ALBUM_COUNT = 24;
  const TRACK_COUNT = 50;
  const GENRE_COUNT = 6;
  const GENRE_ALBUM_COUNT = 8;

  let albums = $state<AlbumSummary[]>([]);
  let tracks = $state<TrackSummary[]>([]);
  let genres = $state<GenreSummary[]>([]);
  let genreAlbums = $state<Record<string, AlbumSummary[]>>({});

  let loading = $state(true);
  let refreshing = $state(false);
  let starting = $state(false);
  let error = $state<string | null>(null);

  let generation = 0;

  onMount(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;

    void api
      .onChanged(() => {
        void draw();
      })
      .then((un) => {
        if (disposed) un();
        else unlisten = un;
      });

    void draw();

    return () => {
      disposed = true;
      unlisten?.();
    };
  });

  function albumKey(album: AlbumSummary): string {
    return `${album.sourceId ?? "local"}:${album.id}`;
  }

  function trackKey(track: TrackSummary): string {
    return `${track.sourceId ?? "local"}:${track.id}`;
  }

  async function draw() {
    const current = ++generation;
    if (albums.length === 0) loading = true;
    refreshing = true;
    error = null;

    try {
      const [nextAlbums, nextTracks, nextGenres] = await Promise.all([
        api.randomAlbums(ALBUM_COUNT),
        api.randomTracks(TRACK_COUNT),
        api.genres(),
      ]);
      if (current !== generation) return;

      albums = nextAlbums;
      tracks = nextTracks;
      genres = nextGenres.slice(0, GENRE_COUNT);
      await loadGenreAlbums(genres, current);
    } catch (cause) {
      if (current !== generation) return;
      error = cause instanceof Error ? cause.message : String(cause);
    } finally {
      if (current === generation) {
        loading = false;
        refreshing = false;
      }
    }
  }

  async function loadGenreAlbums(list: GenreSummary[], current: number) {
    const entries = await Promise.all(
      list.map(async (genre) => {
        try {
          const result = await api.randomAlbums(GENRE_ALBUM_COUNT, genre.name);
          return [genre.name, result] as const;
        } catch {
          return [genre.name, []] as const;
        }
      }),
    );

    if (current !== generation) return;
    genreAlbums = Object.fromEntries(entries);
  }

  async function playRandom(genre: string | null = null) {
    if (starting) return;
    starting = true;
    error = null;

    try {
      const list = await api.randomTracks(TRACK_COUNT, genre);
      if (list.length === 0) {
        error = genre
          ? `Aucun morceau disponible pour le genre « ${genre} ».`
          : "Aucun morceau disponible pour le moment.";
        return;
      }
      if (genre === null) tracks = list;
      await player.playQueue(list.map(toPlayerTrack), 0);
    } catch (cause) {
      error = cause instanceof Error ? cause.message : String(cause);
    } finally {
      starting = false;
    }
  }

  async function queueRandom() {
    if (starting || tracks.length === 0) return;
    starting = true;
    error = null;

    try {
      const list = await api.randomTracks(TRACK_COUNT);
      if (list.length === 0) return;
      await player.addToQueue(list.map(toPlayerTrack));
    } catch (cause) {
      error = cause instanceof Error ? cause.message : String(cause);
    } finally {
      starting = false;
    }
  }

  function playTracks(index: number) {
    if (tracks.length === 0) return;
    void player.playQueue(tracks.map(toPlayerTrack), index);
  }
</script>

<div class="page">
  <header class="page-header">
    <div>
      <div class="title-line">
        <h1>Aléatoire</h1>
        <span class="spark"><Sparkles size={18} /></span>
      </div>
      <p>
        Un nouveau tirage à chaque visite · {albums.length} albums et {tracks.length} titres
        mélangés, local et distant.
      </p>
    </div>

    <div class="toolbar">
      <button class="btn" disabled={refreshing} onclick={() => void draw()}>
        <RefreshCw size={15} />
        {refreshing ? "Tirage…" : "Relancer"}
      </button>
      <button
        class="btn"
        disabled={starting || tracks.length === 0}
        onclick={() => void queueRandom()}
      >
        <ListPlus size={15} />
        Ajouter à la file
      </button>
      <button class="btn primary" disabled={starting} onclick={() => void playRandom()}>
        <Play size={15} fill="currentColor" />
        {starting ? "Préparation…" : "Playlist aléatoire"}
      </button>
    </div>
  </header>

  {#if error}
    <p class="error-inline">{error}</p>
  {/if}

  <div class="page-scroll">
    {#if loading && albums.length === 0}
      <div class="skeleton-grid">
        {#each Array(12) as _, index (index)}
          <div class="skeleton-card">
            <div class="skeleton-cover"><Skeleton height="100%" radius="8px" /></div>
            <Skeleton width="70%" height="13px" />
            <Skeleton width="45%" height="11px" />
          </div>
        {/each}
      </div>
    {:else}
      <section>
        <div class="section-head">
          <h2><Shuffle size={16} /> Albums au hasard</h2>
          <span class="link">Clique sur une pochette pour l'ouvrir</span>
        </div>
        <div class="album-grid">
          {#each albums as album (albumKey(album))}
            <AlbumCard {album} onopen={openAlbum} />
          {/each}
        </div>
      </section>

      {#if tracks.length > 0}
        <section>
          <div class="section-head">
            <h2>Le melting-pot</h2>
            <button class="link" disabled={starting} onclick={() => void playRandom()}>
              Nouveau mélange
            </button>
          </div>
          <div class="track-list">
            {#each tracks as track, index (trackKey(track))}
              <TrackRow {track} {index} onplay={playTracks} />
            {/each}
          </div>
        </section>
      {/if}

      {#if genres.length > 0}
        <section>
          <div class="section-head">
            <h2>Par genre</h2>
            <span class="link">Un mélange différent pour chaque style</span>
          </div>

          <div class="genres">
            {#each genres as genre (genre.name)}
              {@const list = genreAlbums[genre.name] ?? []}
              <div class="genre">
                <div class="genre-head">
                  <div class="genre-title">
                    <h3>{genre.name}</h3>
                    <span>
                      {genre.albumCount} album{genre.albumCount > 1 ? "s" : ""} ·
                      {genre.trackCount} titre{genre.trackCount > 1 ? "s" : ""}
                    </span>
                  </div>
                  <button
                    class="btn"
                    disabled={starting}
                    onclick={() => void playRandom(genre.name)}
                  >
                    <Play size={14} fill="currentColor" />
                    Mélanger
                  </button>
                </div>

                {#if list.length > 0}
                  <div class="album-grid compact">
                    {#each list as album (albumKey(album))}
                      <AlbumCard {album} onopen={openAlbum} />
                    {/each}
                  </div>
                {:else}
                  <p class="genre-empty">Pas encore d'album étiqueté dans ce genre.</p>
                {/if}
              </div>
            {/each}
          </div>
        </section>
      {:else if library.stats.tracks > 0}
        <section>
          <div class="section-head">
            <h2>Par genre</h2>
          </div>
          <div class="genre-notice">
            {#if library.scanning}
              <p>Analyse des tags en cours… les genres apparaîtront dès la fin du scan.</p>
            {:else}
              <p>
                Aucun genre disponible pour l'instant. Si tes fichiers ont un genre dans leurs
                tags, lance une analyse pour remplir cette section.
              </p>
              {#if library.sources.some((source) => source.kind === "local")}
                <button class="btn" onclick={() => void library.rescan()}>
                  <RefreshCw size={15} />
                  Analyser les genres
                </button>
              {:else}
                <span class="link">Resynchronise ton serveur depuis les Réglages.</span>
              {/if}
            {/if}
          </div>
        </section>
      {/if}
    {/if}
  </div>
</div>

<style>
  .title-line {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .spark {
    color: var(--accent);
  }

  section {
    margin-bottom: 30px;
  }

  .section-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 10px;
  }

  h2 {
    display: flex;
    align-items: center;
    gap: 7px;
    margin: 0;
    font-size: 16px;
    font-weight: 650;
    letter-spacing: -0.01em;
  }

  .link {
    color: var(--muted);
    font-size: 12px;
    font-weight: 600;
  }

  .link:hover:not(:disabled) {
    color: var(--text);
    text-decoration: underline;
  }

  .link:disabled {
    opacity: 0.5;
  }

  .album-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(160px, 1fr));
    gap: 14px;
  }

  .album-grid.compact {
    grid-template-columns: repeat(auto-fill, minmax(132px, 1fr));
    gap: 10px;
  }

  .track-list {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .genres {
    display: flex;
    flex-direction: column;
    gap: 26px;
  }

  .genre {
    padding-top: 2px;
  }

  .genre-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 8px;
  }

  .genre-title {
    display: flex;
    align-items: baseline;
    gap: 10px;
    min-width: 0;
  }

  .genre-title h3 {
    margin: 0;
    font-size: 14px;
    font-weight: 650;
    letter-spacing: -0.01em;
  }

  .genre-title span {
    color: var(--muted);
    font-size: 12px;
  }

  .genre-empty {
    margin: 4px 0;
    color: var(--muted);
    font-size: 12px;
  }

  .genre-notice {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    flex-wrap: wrap;
    padding: 14px 16px;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--panel);
  }

  .genre-notice p {
    margin: 0;
    color: var(--muted);
    font-size: 13px;
  }

  .skeleton-cover {
    aspect-ratio: 1;
  }

  @media (max-width: 720px) {
    .genre-title {
      flex-direction: column;
      gap: 2px;
    }
  }
</style>
