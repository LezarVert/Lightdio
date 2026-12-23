<script lang="ts">
  import {
    ArrowDown,
    ArrowUp,
    CloudOff,
    ListEnd,
    ListPlus,
    Play,
    PlayCircle,
    Trash2,
  } from "lucide-svelte";
  import SourceBadge from "../common/SourceBadge.svelte";
  import { formatDuration } from "../../utils/format";
  import { toPlayerTrack } from "../../utils/track";
  import type { TrackSummary } from "../../api/library";
  import { player } from "../../state/player.svelte";
  import { playlists } from "../../state/playlists.svelte";

  let {
    track,
    index,
    onplay,
    onselect,
    showAlbum = true,
    selected = false,
    showIndex = false,
    onremove,
    onmove,
    ondragstart,
    ondrop,
  }: {
    track: TrackSummary;
    index: number;
    onplay: (index: number) => void;
    onselect?: (index: number, event: MouseEvent) => void;
    showAlbum?: boolean;
    selected?: boolean;
    showIndex?: boolean;
    onremove?: (index: number) => void;
    onmove?: (index: number, delta: number) => void;
    ondragstart?: (index: number) => void;
    ondrop?: (index: number) => void;
  } = $props();

  let active = $derived(player.trackId === track.id);
  let menu = $state<{ x: number; y: number } | null>(null);

  function handleClick(event: MouseEvent) {
    if (onselect) onselect(index, event);
    else onplay(index);
  }

  function handleKeydown(event: KeyboardEvent) {
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      onplay(index);
    }
  }

  function openMenu(event: MouseEvent) {
    event.preventDefault();
    const width = 232;
    const height = playlists.items.length > 0 ? 360 : 200;
    menu = {
      x: Math.min(event.clientX, window.innerWidth - width - 8),
      y: Math.min(event.clientY, window.innerHeight - height - 8),
    };
    void playlists.load();
  }

  function addToPlaylist(playlistId: string) {
    closeMenu();
    void playlists.addTracks(playlistId, [track]);
  }

  function closeMenu() {
    menu = null;
  }

  function onWindowKeydown(event: KeyboardEvent) {
    if (event.key === "Escape") closeMenu();
  }

  function play() {
    closeMenu();
    onplay(index);
  }

  function playNext() {
    closeMenu();
    void player.playNext([toPlayerTrack(track)]);
  }

  function addToQueue() {
    closeMenu();
    void player.addToQueue([toPlayerTrack(track)]);
  }
</script>

<svelte:window onclick={closeMenu} onkeydown={onWindowKeydown} />

<div
  class="row"
  class:active
  class:playing={active && player.playing}
  class:selected
  class:with-album={showAlbum}
  role="button"
  tabindex="0"
  aria-label="{track.title} — {track.artist ?? 'artiste inconnu'}"
  onclick={handleClick}
  ondblclick={() => onplay(index)}
  onkeydown={handleKeydown}
  oncontextmenu={openMenu}
  draggable={Boolean(ondragstart)}
  ondragstart={() => ondragstart?.(index)}
  ondragover={(event) => {
    if (ondrop) event.preventDefault();
  }}
  ondrop={(event) => {
    if (!ondrop) return;
    event.preventDefault();
    ondrop(index);
  }}
>
  <span class="index">
    <span class="number">{showIndex ? index + 1 : track.position > 0 ? track.position : index + 1}</span>
    <button class="play-button" aria-label="Lire {track.title}" onclick={(event) => { event.stopPropagation(); play(); }}>
      <Play size={13} fill="currentColor" />
    </button>
  </span>

  <span class="main">
    <span class="title">
      <span class="title-text">{track.title}</span>
      {#if track.cached}
        <span class="offline" title="Disponible hors-ligne" aria-label="Disponible hors-ligne">
          <CloudOff size={13} />
        </span>
      {:else if track.remote}
        <SourceBadge remote iconOnly />
      {/if}
    </span>
    <span class="artist">{track.artist ?? "Artiste inconnu"}</span>
  </span>

  {#if showAlbum}
    <span class="album">{track.album ?? ""}</span>
  {/if}

  <span class="duration">{formatDuration(track.durationMs)}</span>
</div>

{#if menu}
  <div
    class="menu"
    style:left="{menu.x}px"
    style:top="{menu.y}px"
    role="menu"
    tabindex="-1"
    onclick={(event) => event.stopPropagation()}
    onkeydown={(event) => event.stopPropagation()}
  >
    <button class="menu-item" role="menuitem" onclick={play}>
      <PlayCircle size={15} />
      <span>Lire</span>
    </button>
    <button class="menu-item" role="menuitem" onclick={playNext}>
      <ListEnd size={15} />
      <span>Lire ensuite</span>
    </button>
    <button class="menu-item" role="menuitem" onclick={addToQueue}>
      <ListPlus size={15} />
      <span>Ajouter à la file</span>
    </button>

    {#if onmove}
      <div class="menu-separator"></div>
      <button
        class="menu-item"
        role="menuitem"
        disabled={index === 0}
        onclick={() => {
          closeMenu();
          onmove(index, -1);
        }}
      >
        <ArrowUp size={15} />
        <span>Monter</span>
      </button>
      <button
        class="menu-item"
        role="menuitem"
        onclick={() => {
          closeMenu();
          onmove(index, 1);
        }}
      >
        <ArrowDown size={15} />
        <span>Descendre</span>
      </button>
    {/if}

    {#if onremove}
      <button
        class="menu-item danger"
        role="menuitem"
        onclick={() => {
          closeMenu();
          onremove(index);
        }}
      >
        <Trash2 size={15} />
        <span>Retirer de la playlist</span>
      </button>
    {/if}

    <div class="menu-separator"></div>
    <p class="menu-label">Ajouter à une playlist</p>
    {#if playlists.items.length === 0}
      <p class="menu-empty">Aucune playlist</p>
    {:else}
      <div class="menu-playlists">
        {#each playlists.items as playlist (playlist.id)}
          <button class="menu-item" role="menuitem" onclick={() => addToPlaylist(playlist.id)}>
            <ListPlus size={14} />
            <span class="clip">{playlist.name}</span>
          </button>
        {/each}
      </div>
    {/if}
  </div>
{/if}

<style>
  .row {
    display: grid;
    grid-template-columns: 36px minmax(0, 1fr) 56px;
    align-items: center;
    gap: 12px;
    width: 100%;
    padding: 7px 12px;
    border-radius: 6px;
    text-align: left;
    color: var(--text);
    transition: background 120ms ease;
  }

  .row.with-album {
    grid-template-columns: 36px minmax(0, 2.2fr) minmax(0, 1.4fr) 56px;
  }

  .row:hover {
    background: var(--hover);
  }

  .row.selected {
    background: color-mix(in srgb, var(--accent) 14%, transparent);
  }

  .row.active .title {
    color: var(--accent);
  }

  .index {
    display: grid;
    place-items: center;
    color: var(--muted);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }

  .play-button {
    display: none;
    place-items: center;
    color: var(--text);
  }

  .row:hover .number,
  .row:focus-visible .number {
    display: none;
  }

  .row:hover .play-button,
  .row:focus-visible .play-button {
    display: grid;
  }

  .row.playing .index,
  .row.active .index {
    color: var(--accent);
  }

  .main {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }

  .title {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    font-size: 13px;
  }

  .title-text {
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .offline {
    display: grid;
    place-items: center;
    flex-shrink: 0;
    color: var(--accent);
  }

  .artist,
  .album {
    font-size: 12px;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .duration {
    font-size: 12px;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
    text-align: right;
  }

  .menu {
    position: fixed;
    z-index: 40;
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 216px;
    max-width: 260px;
    max-height: min(70vh, 420px);
    overflow-y: auto;
    padding: 6px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: #17171b;
    box-shadow: 0 16px 40px rgba(0, 0, 0, 0.5);
  }

  .menu-item {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 8px 10px;
    border-radius: 6px;
    color: var(--text);
    font-size: 13px;
    text-align: left;
  }

  .menu-item:hover:not(:disabled) {
    background: var(--hover);
  }

  .menu-item:disabled {
    opacity: 0.4;
  }

  .menu-item.danger:hover {
    color: #f5b5b5;
  }

  .menu-separator {
    height: 1px;
    margin: 4px 6px;
    background: var(--border);
  }

  .menu-label {
    margin: 4px 10px 2px;
    color: var(--muted);
    font-size: 11px;
    font-weight: 650;
    letter-spacing: 0.07em;
    text-transform: uppercase;
  }

  .menu-empty {
    margin: 2px 10px 6px;
    color: #6b6b74;
    font-size: 12px;
  }

  .menu-playlists {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .clip {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
