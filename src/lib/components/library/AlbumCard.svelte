<script lang="ts">
  import { Loader2, Play } from "lucide-svelte";
  import Artwork from "../common/Artwork.svelte";
  import SourceBadge from "../common/SourceBadge.svelte";
  import type { AlbumSummary } from "../../api/library";
  import { playAlbum } from "../../utils/album";

  let { album, onopen }: { album: AlbumSummary; onopen: (album: AlbumSummary) => void } = $props();

  let starting = $state(false);

  async function play(event: MouseEvent) {
    event.stopPropagation();
    if (starting) return;
    starting = true;
    try {
      await playAlbum(album);
    } finally {
      starting = false;
    }
  }

  function open() {
    onopen(album);
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.target !== event.currentTarget) return;
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      open();
    }
  }
</script>

<div
  class="card"
  role="button"
  tabindex="0"
  onclick={open}
  onkeydown={onKeydown}
  title="{album.title} — {album.artist ?? ''}"
>
  <span class="cover">
    <Artwork albumId={album.id} coverKey={album.coverKey} size={256} alt={album.title} />
    <span class="source">
      <SourceBadge remote={album.remote} iconOnly overlay />
    </span>
    <button
      class="play"
      aria-label="Lire l'album {album.title}"
      disabled={starting}
      onclick={play}
    >
      {#if starting}
        <Loader2 size={18} class="spin" />
      {:else}
        <Play size={18} fill="currentColor" />
      {/if}
    </button>
  </span>
  <span class="title">{album.title}</span>
  <span class="meta">
    {album.year ? `${album.year} · ` : ""}{album.artist ?? "Artiste inconnu"}
  </span>
</div>

<style>
  .card {
    display: flex;
    flex-direction: column;
    gap: 10px;
    width: 100%;
    padding: 10px;
    border-radius: 10px;
    color: var(--text);
    text-align: left;
    cursor: pointer;
    transition: background 140ms ease;
  }

  .card:hover {
    background: var(--panel-raised);
  }

  .cover {
    position: relative;
    display: block;
    width: 100%;
    aspect-ratio: 1;
    border-radius: 8px;
    overflow: hidden;
    box-shadow: 0 6px 18px rgba(0, 0, 0, 0.35);
  }

  .source {
    position: absolute;
    top: 7px;
    right: 7px;
  }

  .play {
    position: absolute;
    right: 10px;
    bottom: 10px;
    display: grid;
    place-items: center;
    width: 38px;
    height: 38px;
    border-radius: 50%;
    background: var(--accent);
    color: var(--accent-contrast);
    box-shadow: 0 6px 16px rgba(0, 0, 0, 0.45);
    opacity: 0;
    transform: translateY(5px);
    transition:
      opacity 140ms ease,
      transform 140ms ease,
      background 140ms ease;
  }

  .card:hover .play,
  .card:focus-within .play,
  .play:focus-visible {
    opacity: 1;
    transform: translateY(0);
  }

  .play:hover {
    background: #5ee7a9;
  }

  .play:disabled {
    opacity: 1;
    transform: none;
  }

  @media (hover: none) {
    .play {
      opacity: 1;
      transform: none;
    }
  }

  .title {
    font-size: 13px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    margin-top: 2px;
  }

  .meta {
    font-size: 12px;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  :global(.spin) {
    animation: spin 900ms linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
