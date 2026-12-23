<script lang="ts">
  import { Play, ListPlus, Disc3 } from "lucide-svelte";
  import Artwork from "../lib/components/common/Artwork.svelte";
  import EmptyState from "../lib/components/common/EmptyState.svelte";
  import Skeleton from "../lib/components/common/Skeleton.svelte";
  import SourceBadge from "../lib/components/common/SourceBadge.svelte";
  import TrackRow from "../lib/components/library/TrackRow.svelte";
  import * as api from "../lib/api/library";
  import type { AlbumDetail as AlbumDetailData } from "../lib/api/library";
  import { player } from "../lib/state/player.svelte";
  import { router } from "../lib/state/router.svelte";
  import { formatDuration } from "../lib/utils/format";
  import { toPlayerTrack } from "../lib/utils/track";

  let { id }: { id: string } = $props();

  let detail = $state<AlbumDetailData | null>(null);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let selection = $state<string[]>([]);
  let anchor = $state<number | null>(null);

  let tracks = $derived(detail?.tracks ?? []);
  let selectedTracks = $derived(tracks.filter((track) => selection.includes(track.id)));
  let totalDuration = $derived(tracks.reduce((sum, track) => sum + track.durationMs, 0));

  $effect(() => {
    const albumId = id;
    let cancelled = false;

    loading = true;
    error = null;
    detail = null;
    selection = [];
    anchor = null;

    api
      .album(albumId)
      .then((result) => {
        if (cancelled) return;
        if (result) detail = result;
        else error = "Cet album n'existe plus dans la bibliothèque.";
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

  function openArtist() {
    const artistId = detail?.album.artistId;
    if (artistId) router.go({ name: "artist", id: artistId });
  }

  function play(index: number) {
    if (tracks.length === 0) return;
    void player.playQueue(tracks.map(toPlayerTrack), index);
  }

  function toggleSelect(index: number, event: MouseEvent) {
    const track = tracks[index];
    if (!track) return;

    if (event.shiftKey && anchor !== null) {
      const start = Math.min(anchor, index);
      const end = Math.max(anchor, index);
      const range = tracks.slice(start, end + 1).map((item) => item.id);
      selection = Array.from(new Set([...selection, ...range]));
      return;
    }

    if (event.ctrlKey || event.metaKey) {
      selection = selection.includes(track.id)
        ? selection.filter((id) => id !== track.id)
        : [...selection, track.id];
      anchor = index;
      return;
    }

    if (!selection.includes(track.id)) selection = [track.id];
    anchor = index;
  }

  function clearSelection() {
    selection = [];
    anchor = null;
  }

  function selectAll() {
    selection =
      selection.length === tracks.length ? [] : tracks.map((track) => track.id);
  }

  function playSelection() {
    const items = selectedTracks;
    if (items.length === 0) return;
    void player.playQueue(items.map(toPlayerTrack), 0);
  }

  function queueSelection() {
    if (selectedTracks.length === 0) return;
    void player.addToQueue(selectedTracks.map(toPlayerTrack));
  }
</script>

{#if loading}
  <div class="page-scroll">
    <div class="hero">
      <div class="cover"><Skeleton height="100%" radius="10px" /></div>
      <div class="hero-text">
        <Skeleton width="80px" height="11px" />
        <Skeleton width="min(420px, 70vw)" height="34px" />
        <Skeleton width="220px" height="13px" />
        <Skeleton width="140px" height="13px" />
      </div>
    </div>
    <div class="track-skeletons">
      {#each Array(8) as _, index (index)}
        <Skeleton height="34px" />
      {/each}
    </div>
  </div>
{:else if error || !detail}
  <EmptyState
    icon={Disc3}
    title={error ?? "Album introuvable"}
    description="Revenez à la liste des albums pour continuer."
  >
    <button class="btn" onclick={() => router.go({ name: "albums" })}>Retour aux albums</button>
  </EmptyState>
{:else}
  <div class="page">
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
            <SourceBadge remote={false} />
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
            <button
              class="btn"
              disabled={tracks.length === 0}
              onclick={() => void player.addToQueue(tracks.map(toPlayerTrack))}
            >
              <ListPlus size={15} />
              Ajouter à la file
            </button>
          </div>
        </div>
      </div>

      {#if selection.length > 0}
        <div class="selection">
          <span>{selection.length} titre{selection.length > 1 ? "s" : ""} sélectionné{selection.length > 1 ? "s" : ""}</span>
          <div class="toolbar">
            <button class="btn" onclick={playSelection}><Play size={14} /> Lire</button>
            <button class="btn" onclick={queueSelection}><ListPlus size={14} /> Ajouter</button>
            <button class="btn" onclick={clearSelection}>Tout désélectionner</button>
          </div>
        </div>
      {/if}

      <div class="track-head">
        <span class="index">#</span>
        <span class="title-head">
          <span>Titre</span>
          <button class="select-all" onclick={selectAll}>
            {selection.length === tracks.length && tracks.length > 0 ? "Tout désélectionner" : "Tout sélectionner"}
          </button>
        </span>
        <span class="duration">Durée</span>
      </div>

      {#if tracks.length === 0}
        <p class="empty-tracks">Aucun titre dans cet album.</p>
      {:else}
        {#each tracks as track, index (track.id)}
          {#if index === 0 || track.disc !== tracks[index - 1]?.disc}
            <p class="disc">Disque {track.disc > 0 ? track.disc : 1}</p>
          {/if}
          <TrackRow
            {track}
            {index}
            onplay={play}
            onselect={toggleSelect}
            showAlbum={false}
            selected={selection.includes(track.id)}
          />
        {/each}
      {/if}
    </div>
  </div>
{/if}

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

  .selection {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
    margin-bottom: 10px;
    padding: 10px 12px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--panel);
    font-size: 13px;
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

  .track-head .index {
    text-align: center;
  }

  .title-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    min-width: 0;
  }

  .select-all {
    flex-shrink: 0;
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.07em;
    text-transform: uppercase;
  }

  .select-all:hover {
    color: var(--text);
  }

  .track-head .duration {
    text-align: right;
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
