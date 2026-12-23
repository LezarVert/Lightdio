<script lang="ts">
  import { onMount } from "svelte";
  import { CloudOff, Disc3, FileAudio, FolderPlus, Library, Shuffle, Users } from "lucide-svelte";
  import AlbumCard from "../lib/components/library/AlbumCard.svelte";
  import TrackRow from "../lib/components/library/TrackRow.svelte";
  import EmptyState from "../lib/components/common/EmptyState.svelte";
  import Skeleton from "../lib/components/common/Skeleton.svelte";
  import * as api from "../lib/api/library";
  import * as cache from "../lib/api/cache";
  import type { TrackSummary } from "../lib/api/library";
  import { player } from "../lib/state/player.svelte";
  import { library } from "../lib/state/library.svelte";
  import { router } from "../lib/state/router.svelte";
  import { openAlbum } from "../lib/utils/navigation";
  import { pickAudioFile, pickDirectory } from "../lib/utils/picker";
  import { toPlayerTrack } from "../lib/utils/track";

  let adding = $state(false);
  let opening = $state(false);
  let mixing = $state(false);
  let recent = $state<TrackSummary[]>([]);
  let offlineTracks = $state<TrackSummary[]>([]);
  let randomAlbums = $state<api.AlbumSummary[]>([]);

  $effect(() => {
    // Recharge quand le morceau courant change : l'historique vient d'être écrit.
    void player.trackId;
    void loadRecent();
    void loadOffline();
  });

  onMount(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;

    void loadRandomAlbums();

    void cache
      .onCached(() => {
        void loadOffline();
      })
      .then((un) => {
        if (disposed) un();
        else unlisten = un;
      });

    return () => {
      disposed = true;
      unlisten?.();
    };
  });

  async function loadRecent() {
    try {
      recent = await api.recent(8);
    } catch {
      // Historique indisponible : la section reste masquée.
    }
  }

  async function loadOffline() {
    try {
      offlineTracks = await cache.offline(8);
    } catch {
      // Cache indisponible : la section reste masquée.
    }
  }

  async function loadRandomAlbums() {
    try {
      randomAlbums = await api.randomAlbums(12);
    } catch {
      // Tirage indisponible : la section reste masquée.
    }
  }

  async function playRandomMix() {
    if (mixing) return;
    mixing = true;
    try {
      const list = await api.randomTracks(50);
      if (list.length > 0) {
        await player.playQueue(list.map(toPlayerTrack), 0);
      }
    } catch {
      // Le lecteur affiche déjà ses propres erreurs.
    } finally {
      mixing = false;
    }
  }

  function playRecent(index: number) {
    if (recent.length === 0) return;
    void player.playQueue(recent.map(toPlayerTrack), index);
  }

  function playOffline(index: number) {
    if (offlineTracks.length === 0) return;
    void player.playQueue(offlineTracks.map(toPlayerTrack), index);
  }

  async function addFolder() {
    adding = true;
    try {
      const path = await pickDirectory();
      if (path) await library.addRoot(path);
    } finally {
      adding = false;
    }
  }

  async function playFile() {
    opening = true;
    try {
      const path = await pickAudioFile();
      if (!path) return;

      const filename = path.split(/[\\/]/).pop() ?? path;
      const title = filename.replace(/\.[^.]+$/, "");

      await player.playQueue([{ id: path, uri: path, title, artist: null, durationMs: null }], 0);
    } finally {
      opening = false;
    }
  }
</script>

<div class="page">
  {#if library.isEmpty && !library.loading && library.sources.length === 0}
    <EmptyState
      icon={Library}
      title="Votre bibliothèque est vide"
      description="Choisissez un dossier de musique : Lightdio l'indexe et affiche albums, artistes et titres."
    >
      <button class="btn primary" disabled={adding} onclick={addFolder}>
        <FolderPlus size={15} />
        {adding ? "Sélection…" : "Ajouter un dossier"}
      </button>
      <button class="btn" disabled={opening} onclick={playFile}>
        <FileAudio size={15} />
        {opening ? "Ouverture…" : "Lire un fichier"}
      </button>
    </EmptyState>
  {:else if library.loading && library.albums.length === 0}
    <div class="skeleton-grid">
      {#each Array(8) as _, index (index)}
        <div class="skeleton-card">
          <div class="skeleton-cover"><Skeleton height="100%" radius="8px" /></div>
          <Skeleton width="70%" height="13px" />
          <Skeleton width="45%" height="11px" />
        </div>
      {/each}
    </div>
  {:else}
    <div class="page-scroll">
      <header class="hero">
        <div>
          <span class="eyebrow">Votre musique</span>
          <h1>Accueil</h1>
          <p>
            {library.stats.albums} album{library.stats.albums > 1 ? "s" : ""} ·
            {library.stats.artists} artiste{library.stats.artists > 1 ? "s" : ""} ·
            {library.stats.tracks} titre{library.stats.tracks > 1 ? "s" : ""}
          </p>
        </div>
        <div class="toolbar">
          <button class="btn" disabled={mixing} onclick={() => void playRandomMix()}>
            <Shuffle size={15} />
            {mixing ? "Mélange…" : "Mélange aléatoire"}
          </button>
          <button class="btn" onclick={() => router.go({ name: "artists" })}>
            <Users size={15} />
            Artistes
          </button>
          <button class="btn primary" onclick={() => router.go({ name: "albums" })}>
            <Disc3 size={15} />
            Tous les albums
          </button>
        </div>
      </header>

      {#if recent.length > 0}
        <section>
          <div class="section-head">
            <h2>Récemment écoutés</h2>
          </div>
          <div class="recent">
            {#each recent as track, index (track.id)}
              <TrackRow {track} {index} onplay={playRecent} />
            {/each}
          </div>
        </section>
      {/if}

      {#if offlineTracks.length > 0}
        <section>
          <div class="section-head">
            <h2><CloudOff size={16} /> Hors-ligne</h2>
            <span class="link">Morceaux distants conservés sur cet appareil</span>
          </div>
          <div class="recent">
            {#each offlineTracks as track, index (`${track.sourceId ?? "local"}:${track.id}`)}
              <TrackRow {track} {index} onplay={playOffline} />
            {/each}
          </div>
        </section>
      {/if}

      {#if randomAlbums.length > 0}
        <section>
          <div class="section-head">
            <h2><Shuffle size={16} /> Albums aléatoires</h2>
            <div class="section-actions">
              <button class="link" onclick={() => void loadRandomAlbums()}>Nouveau tirage</button>
              <button class="link" onclick={() => router.go({ name: "random" })}>Tout voir</button>
            </div>
          </div>
          <div class="album-grid">
            {#each randomAlbums as album (`${album.sourceId ?? "local"}:${album.id}`)}
              <AlbumCard {album} onopen={openAlbum} />
            {/each}
          </div>
        </section>
      {/if}

      {#if library.recent.length > 0}
        <section>
          <div class="section-head">
            <h2>Ajoutés récemment</h2>
            <button class="link" onclick={() => router.go({ name: "albums" })}>Tout voir</button>
          </div>
          <div class="album-grid">
            {#each library.recent as album (`${album.sourceId ?? "local"}:${album.id}`)}
              <AlbumCard {album} onopen={openAlbum} />
            {/each}
          </div>
        </section>
      {/if}

    </div>
  {/if}
</div>

<style>
  .hero {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 16px;
    flex-wrap: wrap;
    padding: 12px 0 24px;
  }

  .eyebrow {
    color: var(--muted);
    font-size: 11px;
    font-weight: 650;
    letter-spacing: 0.09em;
    text-transform: uppercase;
  }

  h1 {
    margin: 2px 0 0;
    font-size: 30px;
    font-weight: 700;
    letter-spacing: -0.035em;
  }

  .hero p {
    margin: 6px 0 0;
    color: var(--muted);
    font-size: 13px;
  }

  section {
    margin-bottom: 28px;
  }

  .section-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 10px;
  }

  h2 {
    margin: 0 0 10px;
    font-size: 16px;
    font-weight: 650;
    letter-spacing: -0.01em;
  }

  .section-head h2 {
    display: flex;
    align-items: center;
    gap: 7px;
    margin-bottom: 0;
  }

  .section-actions {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .link {
    color: var(--muted);
    font-size: 12px;
    font-weight: 600;
  }

  .link:hover {
    color: var(--text);
    text-decoration: underline;
  }

  .album-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(160px, 1fr));
    gap: 14px;
  }

  .recent {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .skeleton-cover {
    aspect-ratio: 1;
  }
</style>
