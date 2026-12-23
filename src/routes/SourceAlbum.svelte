<script lang="ts">
  import { onMount } from "svelte";
  import { Disc3, ListPlus, Play } from "lucide-svelte";
  import Artwork from "../lib/components/common/Artwork.svelte";
  import EmptyState from "../lib/components/common/EmptyState.svelte";
  import Skeleton from "../lib/components/common/Skeleton.svelte";
  import SourceBadge from "../lib/components/common/SourceBadge.svelte";
  import TrackRow from "../lib/components/library/TrackRow.svelte";
  import * as localApi from "../lib/api/library";
  import * as api from "../lib/api/sources";
  import * as cache from "../lib/api/cache";
  import type { AlbumDetail } from "../lib/api/library";
  import { library } from "../lib/state/library.svelte";
  import { player } from "../lib/state/player.svelte";
  import { router } from "../lib/state/router.svelte";
  import { formatDuration } from "../lib/utils/format";
  import { toPlayerTrack } from "../lib/utils/track";

  let { sourceId, id }: { sourceId: number; id: string } = $props();

  let detail = $state<AlbumDetail | null>(null);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let generation = 0;

  let tracks = $derived(detail?.tracks ?? []);
  let totalDuration = $derived(tracks.reduce((sum, track) => sum + track.durationMs, 0));
  let source = $derived(
    library.sources.find((item) => item.id === sourceId) ?? null,
  );
  let sourceLabel = $derived(source?.label ?? null);

  async function load(server: number, albumId: string) {
    const current = ++generation;
    loading = true;
    error = null;

    try {
      const result =
        source?.kind === "local"
          ? await localApi.album(albumId)
          : await api.album(server, albumId);
      if (current !== generation) return;
      if (!result) throw new Error("Cet album n'existe plus dans la bibliothèque.");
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

  onMount(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;

    void cache
      .onCached((change) => {
        if (change.sourceId !== sourceId) return;
        const current = detail;
        if (!current) return;
        const track = current.tracks.find((item) => item.id === change.trackId);
        if (!track) return;
        track.cached = true;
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

  function play(index: number) {
    if (tracks.length === 0) return;
    void player.playQueue(tracks.map(toPlayerTrack), index);
  }

  function queueAll() {
    if (tracks.length === 0) return;
    void player.addToQueue(tracks.map(toPlayerTrack));
  }

  function openArtist() {
    const artistId = detail?.album.artistId;
    if (artistId) router.go({ name: "source-artist", sourceId, id: artistId });
  }

  function message(): string {
    return error ?? "Album indisponible.";
  }
</script>

<div class="page">
  {#if loading && !detail}
    <div class="page-scroll">
      <div class="hero">
        <div class="cover"><Skeleton height="100%" radius="10px" /></div>
        <div class="hero-text">
          <Skeleton width="80px" height="11px" />
          <Skeleton width="min(420px, 70vw)" height="34px" />
          <Skeleton width="220px" height="13px" />
        </div>
      </div>
      <div class="track-skeletons">
        {#each Array(8) as _, index (index)}
          <Skeleton height="34px" />
        {/each}
      </div>
    </div>
  {:else if error || !detail}
    <EmptyState icon={Disc3} title="Album indisponible" description={message()}>
      <button class="btn primary" onclick={() => void load(sourceId, id)}>Réessayer</button>
    </EmptyState>
  {:else}
    <div class="page-scroll">
      <div class="hero">
        <div class="cover">
          <Artwork
            albumId={detail.album.id}
            coverKey={detail.album.coverKey}
            size={1000}
            alt={detail.album.title}
          />
        </div>

        <div class="hero-text">
          <div class="eyebrow-row">
            <span class="eyebrow">Album</span>
            <SourceBadge remote={source?.kind === "subsonic"} label={sourceLabel} />
          </div>
          <h1>{detail.album.title}</h1>
          <p class="byline">
            {#if detail.album.artistId}
              <button class="artist-link" onclick={openArtist}>
                {detail.album.artist ?? "Artiste inconnu"}
              </button>
            {:else}
              <span>{detail.album.artist ?? "Artiste inconnu"}</span>
            {/if}
            {#if detail.album.year}
              <span class="dot">·</span>
              <span>{detail.album.year}</span>
            {/if}
            <span class="dot">·</span>
            <span>{tracks.length} titre{tracks.length > 1 ? "s" : ""}</span>
            <span class="dot">·</span>
            <span>{formatDuration(totalDuration)}</span>
          </p>

          <div class="hero-actions">
            <button class="btn primary" disabled={tracks.length === 0} onclick={() => play(0)}>
              <Play size={15} fill="currentColor" />
              Lire
            </button>
            <button class="btn" disabled={tracks.length === 0} onclick={queueAll}>
              <ListPlus size={15} />
              Ajouter à la file
            </button>
          </div>
        </div>
      </div>

      <div class="track-head">
        <span class="index">#</span>
        <span>Titre</span>
        <span class="duration">Durée</span>
      </div>

      {#if tracks.length === 0}
        <p class="empty-tracks">Aucun titre dans cet album.</p>
      {:else}
        {#each tracks as track, index (track.id)}
          {#if index === 0 || track.disc !== tracks[index - 1]?.disc}
            <p class="disc">Disque {track.disc > 0 ? track.disc : 1}</p>
          {/if}
          <TrackRow {track} {index} onplay={play} showAlbum={false} />
        {/each}
      {/if}
    </div>
  {/if}
</div>

<style>
  .hero {
    display: flex;
    align-items: flex-end;
    gap: 26px;
    padding: 12px 0 28px;
  }

  .cover {
    flex-shrink: 0;
    width: 200px;
    height: 200px;
    border-radius: 10px;
    overflow: hidden;
    box-shadow: 0 18px 40px rgba(0, 0, 0, 0.45);
  }

  .hero-text {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
    padding-bottom: 4px;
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

  h1 {
    margin: 0;
    font-size: clamp(30px, 5vw, 52px);
    line-height: 1.04;
    font-weight: 750;
    letter-spacing: -0.035em;
    overflow-wrap: anywhere;
  }

  .byline {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
    margin: 0;
    color: var(--muted);
    font-size: 13px;
  }

  .artist-link {
    color: var(--text);
    font-weight: 600;
  }

  .artist-link:hover {
    text-decoration: underline;
  }

  .dot {
    color: #5f5f68;
  }

  .hero-actions {
    display: flex;
    gap: 10px;
    margin-top: 8px;
  }

  .track-head {
    display: grid;
    grid-template-columns: 36px minmax(0, 1fr) 56px;
    align-items: center;
    gap: 12px;
    padding: 0 12px 6px;
    border-bottom: 1px solid var(--border);
    margin-bottom: 8px;
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.07em;
    text-transform: uppercase;
  }

  .track-head .index,
  .track-head .duration {
    text-align: center;
  }

  .disc {
    margin: 16px 12px 4px;
    color: var(--muted);
    font-size: 12px;
    font-weight: 600;
  }

  .empty-tracks {
    color: var(--muted);
    padding: 24px 12px;
  }

  .track-skeletons {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-top: 8px;
  }

  @media (max-width: 720px) {
    .hero {
      flex-direction: column;
      align-items: flex-start;
    }

    .cover {
      width: 150px;
      height: 150px;
    }
  }
</style>
