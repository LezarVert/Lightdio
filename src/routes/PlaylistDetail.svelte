<script lang="ts">
  import { ListMusic, ListPlus, Pencil, Play, Trash2 } from "lucide-svelte";
  import EmptyState from "../lib/components/common/EmptyState.svelte";
  import Skeleton from "../lib/components/common/Skeleton.svelte";
  import TrackRow from "../lib/components/library/TrackRow.svelte";
  import * as api from "../lib/api/playlists";
  import type { PlaylistDetail } from "../lib/api/playlists";
  import { player } from "../lib/state/player.svelte";
  import { playlists } from "../lib/state/playlists.svelte";
  import { router } from "../lib/state/router.svelte";
  import { formatDuration } from "../lib/utils/format";
  import { toPlayerTrack } from "../lib/utils/track";

  let { id }: { id: string } = $props();

  let detail = $state<PlaylistDetail | null>(null);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let generation = 0;

  let renaming = $state(false);
  let newName = $state("");

  let dragFrom = $state<number | null>(null);

  let tracks = $derived(detail?.tracks ?? []);
  let totalDuration = $derived(tracks.reduce((sum, track) => sum + track.durationMs, 0));

  async function load(playlistId: string) {
    const current = ++generation;
    loading = true;
    error = null;

    try {
      const result = await api.detail(playlistId);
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
    void load(id);
  });

  function apply(result: PlaylistDetail) {
    detail = result;
  }

  function play(index: number) {
    if (tracks.length === 0) return;
    void player.playQueue(tracks.map(toPlayerTrack), index);
  }

  function queueAll() {
    if (tracks.length === 0) return;
    void player.addToQueue(tracks.map(toPlayerTrack));
  }

  async function removeTrack(index: number) {
    try {
      apply(await api.removeTrack(id, index));
      await playlists.load(true);
    } catch (cause) {
      error = cause instanceof Error ? cause.message : String(cause);
    }
  }

  async function moveTrack(index: number, delta: number) {
    const target = index + delta;
    if (target < 0 || target >= tracks.length) return;
    try {
      apply(await api.moveTrack(id, index, target));
    } catch (cause) {
      error = cause instanceof Error ? cause.message : String(cause);
    }
  }

  function dragStart(index: number) {
    dragFrom = index;
  }

  function drop(index: number) {
    if (dragFrom !== null && dragFrom !== index) {
      void moveTrack(dragFrom, index - dragFrom);
    }
    dragFrom = null;
  }

  function startRename() {
    if (!detail) return;
    newName = detail.playlist.name;
    renaming = true;
  }

  async function rename(event: SubmitEvent) {
    event.preventDefault();
    const name = newName.trim();
    if (!name) return;

    if (await playlists.rename(id, name)) {
      renaming = false;
      await load(id);
    }
  }

  async function removePlaylist() {
    if (!detail) return;
    if (!window.confirm(`Supprimer la playlist « ${detail.playlist.name} » ?`)) return;
    if (await playlists.remove(id)) {
      router.go({ name: "playlists" });
    }
  }
</script>

<div class="page">
  {#if loading && !detail}
    <div class="page-scroll">
      <div class="hero">
        <Skeleton width="160px" height="160px" radius="10px" />
        <div class="hero-text">
          <Skeleton width="70px" height="11px" />
          <Skeleton width="min(380px, 60vw)" height="34px" />
          <Skeleton width="200px" height="13px" />
        </div>
      </div>
      <div class="track-skeletons">
        {#each Array(8) as _, index (index)}
          <Skeleton height="34px" />
        {/each}
      </div>
    </div>
  {:else if error || !detail}
    <EmptyState icon={ListMusic} title="Playlist indisponible" description={error ?? "Playlist introuvable."}>
      <button class="btn primary" onclick={() => void load(id)}>Réessayer</button>
    </EmptyState>
  {:else}
    <div class="page-scroll">
      <div class="hero">
        <div class="cover"><ListMusic size={56} /></div>

        <div class="hero-text">
          <span class="eyebrow">Playlist</span>
          {#if renaming}
            <form class="rename" onsubmit={rename}>
              <input bind:value={newName} aria-label="Nom de la playlist" required />
              <button class="btn primary" type="submit">Enregistrer</button>
              <button class="btn" type="button" onclick={() => (renaming = false)}>Annuler</button>
            </form>
          {:else}
            <h1>{detail.playlist.name}</h1>
          {/if}
          <p class="byline">
            <span>{tracks.length} titre{tracks.length > 1 ? "s" : ""}</span>
            {#if totalDuration > 0}
              <span class="dot">·</span>
              <span>{formatDuration(totalDuration)}</span>
            {/if}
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
            <button class="btn" onclick={startRename}>
              <Pencil size={14} />
              Renommer
            </button>
            <button class="btn danger" onclick={removePlaylist}>
              <Trash2 size={14} />
              Supprimer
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
        <p class="empty-tracks">
          Cette playlist est vide. Ajoutez des titres depuis la bibliothèque (clic droit sur un
          morceau → « Ajouter à une playlist »).
        </p>
      {:else}
        {#each tracks as track, index (index)}
          <TrackRow
            {track}
            {index}
            onplay={play}
            showAlbum={false}
            showIndex
            onremove={removeTrack}
            onmove={moveTrack}
            ondragstart={dragStart}
            ondrop={drop}
          />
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
    display: grid;
    place-items: center;
    flex-shrink: 0;
    width: 160px;
    height: 160px;
    border-radius: 10px;
    background: var(--panel-raised);
    color: var(--muted);
    box-shadow: 0 18px 40px rgba(0, 0, 0, 0.45);
  }

  .hero-text {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
    padding-bottom: 4px;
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

  .dot {
    color: #5f5f68;
  }

  .hero-actions {
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
    margin-top: 8px;
  }

  .btn.danger {
    color: #f5b5b5;
  }

  .btn.danger:hover:not(:disabled) {
    border-color: #6d3a3a;
  }

  .rename {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .rename input {
    height: 36px;
    padding: 0 12px;
    border-radius: 8px;
    border: 1px solid var(--border);
    background: var(--panel);
    color: var(--text);
    font: inherit;
    outline: none;
  }

  .rename input:focus {
    border-color: var(--accent);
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

  .empty-tracks {
    color: var(--muted);
    padding: 24px 12px;
    max-width: 560px;
  }

  .track-skeletons {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-top: 8px;
  }
</style>
