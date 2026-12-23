<script lang="ts">
  import {
    ListMusic,
    Music2,
    Pause,
    Play,
    Repeat,
    Repeat1,
    Shuffle,
    SkipBack,
    SkipForward,
    Volume2,
    VolumeX,
  } from "lucide-svelte";
  import Artwork from "../common/Artwork.svelte";
  import SourceBadge from "../common/SourceBadge.svelte";
  import { library } from "../../state/library.svelte";
  import { player } from "../../state/player.svelte";
  import { router } from "../../state/router.svelte";
  import { formatDuration } from "../../utils/format";

  let dragging = $state(false);
  let dragMs = $state(0);

  let position = $derived(dragging ? dragMs : player.positionMs);
  let remoteSource = $derived(
    typeof player.track?.sourceId === "number"
      ? library.sources.find((source) => source.id === player.track?.sourceId) ?? null
      : null,
  );

  function positionAt(event: { clientX: number; currentTarget: HTMLElement }): number {
    const rect = event.currentTarget.getBoundingClientRect();
    const ratio = Math.min(Math.max((event.clientX - rect.left) / rect.width, 0), 1);
    return Math.round(ratio * player.durationMs);
  }

  function startDrag(event: PointerEvent & { currentTarget: HTMLDivElement }) {
    if (!player.hasTrack || player.durationMs <= 0) return;
    dragging = true;
    dragMs = positionAt(event);
    event.currentTarget.setPointerCapture(event.pointerId);
  }

  function moveDrag(event: PointerEvent & { currentTarget: HTMLDivElement }) {
    if (!dragging) return;
    dragMs = positionAt(event);
  }

  function endDrag(event: PointerEvent & { currentTarget: HTMLDivElement }) {
    if (!dragging) return;
    const target = positionAt(event);
    dragging = false;
    void player.seek(target);
  }

  function seekFromKeyboard(event: KeyboardEvent) {
    if (!player.hasTrack || player.durationMs <= 0) return;

    const step = event.shiftKey ? 15_000 : 5_000;
    if (event.key === "ArrowRight") {
      event.preventDefault();
      void player.seek(Math.min(player.positionMs + step, player.durationMs));
    } else if (event.key === "ArrowLeft") {
      event.preventDefault();
      void player.seek(Math.max(player.positionMs - step, 0));
    }
  }

  function changeVolume(event: Event & { currentTarget: HTMLInputElement }) {
    void player.setVolume(Number(event.currentTarget.value));
  }

  function openAlbum() {
    const track = player.track;
    if (!track?.albumId) return;
    if (typeof track.sourceId === "number") {
      router.go({ name: "source-album", sourceId: track.sourceId, id: track.albumId });
    } else {
      router.go({ name: "album", id: track.albumId });
    }
  }

  function openArtist() {
    const track = player.track;
    if (!track?.artistId) return;
    if (typeof track.sourceId === "number") {
      router.go({ name: "source-artist", sourceId: track.sourceId, id: track.artistId });
    } else {
      router.go({ name: "artist", id: track.artistId });
    }
  }
</script>

<footer class="player">
  <div class="track">
    <button
      class="cover"
      disabled={!player.track?.albumId}
      aria-label="Ouvrir l'album"
      onclick={openAlbum}
    >
      {#if player.track?.albumId}
        <Artwork
          albumId={player.track.albumId}
          coverKey={player.track.coverKey ?? null}
          size={256}
          alt={player.track.title}
        />
      {:else}
        <Music2 size={20} />
      {/if}
    </button>
    <div class="meta">
      <button class="title" disabled={!player.track?.albumId} onclick={openAlbum}>
        {player.track?.title ?? "Aucune lecture"}
      </button>
      <div class="artist-line">
        <button
          class="artist"
          disabled={!player.track?.artistId}
          onclick={openArtist}
        >
          {player.track?.artist ?? "—"}
        </button>
        {#if player.track}
          <SourceBadge remote={remoteSource !== null} label={remoteSource?.label} />
        {/if}
      </div>
    </div>
  </div>

  <div class="center">
    <div class="controls">
      <button
        class="ctrl"
        class:active={player.shuffle}
        aria-label="Aléatoire"
        aria-pressed={player.shuffle}
        disabled={!player.hasTrack}
        onclick={() => void player.toggleShuffle()}
      >
        <Shuffle size={16} />
      </button>
      <button
        class="ctrl"
        disabled={!player.hasTrack}
        aria-label="Précédent"
        onclick={() => player.previous()}
      >
        <SkipBack size={18} />
      </button>
      <button
        class="play"
        disabled={!player.hasTrack}
        aria-label={player.playing ? "Pause" : "Lecture"}
        onclick={() => player.toggle()}
      >
        {#if player.playing}
          <Pause size={18} />
        {:else}
          <Play size={18} />
        {/if}
      </button>
      <button
        class="ctrl"
        disabled={!player.hasTrack}
        aria-label="Suivant"
        onclick={() => player.next()}
      >
        <SkipForward size={18} />
      </button>
      <button
        class="ctrl"
        class:active={player.repeat !== "off"}
        aria-label={`Répéter : ${player.repeat}`}
        aria-pressed={player.repeat !== "off"}
        disabled={!player.hasTrack}
        onclick={() => void player.cycleRepeat()}
      >
        {#if player.repeat === "one"}
          <Repeat1 size={16} />
        {:else}
          <Repeat size={16} />
        {/if}
      </button>
    </div>

    <div class="progress">
      <span class="time">{formatDuration(position)}</span>
      <div
        class="bar"
        role="slider"
        tabindex="0"
        aria-label="Position"
        aria-valuemin="0"
        aria-valuemax={player.durationMs}
        aria-valuenow={position}
        aria-valuetext={`${formatDuration(position)} sur ${formatDuration(player.durationMs)}`}
        onpointerdown={startDrag}
        onpointermove={moveDrag}
        onpointerup={endDrag}
        onpointercancel={endDrag}
        onkeydown={seekFromKeyboard}
      >
        <span class="fill" style:width="{player.durationMs > 0 ? (position / player.durationMs) * 100 : 0}%"></span>
      </div>
      <span class="time">{formatDuration(player.durationMs)}</span>
    </div>
  </div>

  <div class="volume">
    <button
      class="ctrl"
      class:active={player.queueOpen}
      aria-label="File d'attente"
      aria-pressed={player.queueOpen}
      onclick={() => player.toggleQueue()}
    >
      <ListMusic size={17} />
    </button>
    <button class="ctrl" aria-label={player.volume > 0 ? "Couper le son" : "Rétablir le son"} onclick={() => void player.toggleMute()}>
      {#if player.volume > 0}
        <Volume2 size={16} />
      {:else}
        <VolumeX size={16} />
      {/if}
    </button>
    <input
      type="range"
      min="0"
      max="100"
      step="1"
      value={player.volume}
      aria-label="Volume"
      oninput={changeVolume}
    />
  </div>
</footer>

<style>
  .player {
    display: grid;
    grid-template-columns: minmax(180px, 1fr) minmax(320px, 2fr) minmax(160px, 1fr);
    align-items: center;
    gap: 16px;
    padding: 0 20px;
    height: var(--player-h);
    background: #0d0d0f;
    border-top: 1px solid var(--border);
  }

  .track {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }

  .cover {
    display: grid;
    place-items: center;
    width: 48px;
    height: 48px;
    flex-shrink: 0;
    border-radius: 6px;
    overflow: hidden;
    background: var(--panel-raised);
    color: var(--muted);
  }

  .cover:disabled {
    cursor: default;
  }

  .meta {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .artist-line {
    display: flex;
    align-items: center;
    gap: 7px;
    min-width: 0;
  }

  .title,
  .artist {
    text-align: left;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 100%;
  }

  .artist-line .artist {
    min-width: 0;
  }

  .title {
    font-size: 13px;
    font-weight: 550;
  }

  .title:hover:not(:disabled),
  .artist:hover:not(:disabled) {
    text-decoration: underline;
  }

  .title:disabled,
  .artist:disabled {
    cursor: default;
  }

  .artist {
    font-size: 12px;
    color: var(--muted);
  }

  .center {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
  }

  .controls {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .ctrl {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 50%;
    color: var(--muted);
    transition:
      color 120ms ease,
      background 120ms ease;
  }

  .ctrl:hover:not(:disabled) {
    color: var(--text);
    background: var(--hover);
  }

  .ctrl.active {
    color: var(--accent);
  }

  .ctrl:disabled,
  .play:disabled {
    opacity: 0.4;
  }

  .play {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 50%;
    background: var(--text);
    color: var(--bg);
    transition: transform 120ms ease;
  }

  .play:hover:not(:disabled) {
    transform: scale(1.06);
  }

  .progress {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    max-width: 520px;
  }

  .time {
    color: var(--muted);
    font-size: 11px;
    font-variant-numeric: tabular-nums;
    width: 36px;
    text-align: center;
  }

  .bar {
    flex: 1;
    height: 4px;
    border-radius: 999px;
    background: #2c2c33;
    cursor: pointer;
    position: relative;
    touch-action: none;
  }

  .bar::after {
    /* Zone de clic plus confortable que la barre visuelle. */
    content: "";
    position: absolute;
    inset: -6px 0;
  }

  .fill {
    display: block;
    height: 100%;
    background: var(--text);
    border-radius: inherit;
    pointer-events: none;
  }

  .volume {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 6px;
    color: var(--muted);
  }

  .volume input {
    width: 90px;
    accent-color: var(--accent);
  }
</style>
