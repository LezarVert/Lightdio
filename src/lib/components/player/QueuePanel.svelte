<script lang="ts">
  import { GripVertical, Music2, X } from "lucide-svelte";
  import Artwork from "../common/Artwork.svelte";
  import { player } from "../../state/player.svelte";
  import { formatDuration } from "../../utils/format";

  const rowHeight = 56;
  const overscan = 6;

  let container = $state<HTMLDivElement | null>(null);
  let height = $state(0);
  let scrollTop = $state(0);
  let dragFrom = $state<number | null>(null);
  let overIndex = $state<number | null>(null);

  let start = $derived(Math.max(0, Math.floor(scrollTop / rowHeight) - overscan));
  let end = $derived(
    Math.min(player.queue.length, Math.ceil((scrollTop + height) / rowHeight) + overscan),
  );
  let rows = $derived(
    player.queue.slice(start, end).map((track, offset) => ({
      track,
      index: start + offset,
    })),
  );

  $effect(() => {
    const element = container;
    if (!element) return;

    const measure = () => (height = element.clientHeight);
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    measure();

    return () => observer.disconnect();
  });

  function dragStart(index: number) {
    dragFrom = index;
  }

  function dragOver(event: DragEvent, index: number) {
    event.preventDefault();
    overIndex = index;
  }

  function drop(index: number) {
    if (dragFrom !== null && dragFrom !== index) {
      void player.moveInQueue(dragFrom, index);
    }
    dragFrom = null;
    overIndex = null;
  }
</script>

<aside class="queue" aria-label="File d'attente">
  <header>
    <div>
      <h2>File d'attente</h2>
      <p>{player.queue.length} titre{player.queue.length > 1 ? "s" : ""}</p>
    </div>
    <button class="icon" aria-label="Fermer la file" onclick={() => player.toggleQueue()}>
      <X size={17} />
    </button>
  </header>

  {#if player.queue.length === 0}
    <div class="empty">
      <Music2 size={22} />
      <p>La file est vide.</p>
    </div>
  {:else}
    <div
      class="viewport"
      bind:this={container}
      onscroll={(event) => (scrollTop = event.currentTarget.scrollTop)}
    >
      <div class="spacer" style:height="{player.queue.length * rowHeight}px">
        {#each rows as row (row.index)}
          <div
            class="row"
            class:current={row.index === player.index}
            class:over={overIndex === row.index}
            style:top="{row.index * rowHeight}px"
            role="button"
            tabindex="0"
            draggable="true"
            aria-label="{row.track.title} — {row.track.artist ?? 'artiste inconnu'}"
            onclick={() => void player.jump(row.index)}
            onkeydown={(event) => {
              if (event.key === "Enter" || event.key === " ") {
                event.preventDefault();
                void player.jump(row.index);
              }
            }}
            ondragstart={() => dragStart(row.index)}
            ondragover={(event) => dragOver(event, row.index)}
            ondrop={() => drop(row.index)}
            ondragend={() => {
              dragFrom = null;
              overIndex = null;
            }}
          >
            <span class="grip" aria-hidden="true"><GripVertical size={14} /></span>
            <span class="cover">
              {#if row.track.albumId}
                <Artwork
                  albumId={row.track.albumId}
                  coverKey={row.track.coverKey ?? null}
                  size={256}
                  alt={row.track.title}
                />
              {:else}
                <Music2 size={14} />
              {/if}
            </span>
            <span class="meta">
              <span class="title">{row.track.title}</span>
              <span class="artist">{row.track.artist ?? "Artiste inconnu"}</span>
            </span>
            <span class="duration">{formatDuration(row.track.durationMs ?? 0)}</span>
            <button
              class="remove"
              aria-label="Retirer {row.track.title} de la file"
              onclick={(event) => {
                event.stopPropagation();
                void player.removeFromQueue(row.index);
              }}
            >
              <X size={14} />
            </button>
          </div>
        {/each}
      </div>
    </div>
  {/if}
</aside>

<style>
  .queue {
    position: fixed;
    top: 0;
    right: 0;
    bottom: var(--player-h);
    z-index: 30;
    display: flex;
    flex-direction: column;
    width: 340px;
    background: #101012;
    border-left: 1px solid var(--border);
    box-shadow: -18px 0 40px rgba(0, 0, 0, 0.35);
  }

  header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
    padding: 16px 16px 12px;
    border-bottom: 1px solid var(--border);
  }

  h2 {
    margin: 0;
    font-size: 15px;
    font-weight: 650;
    letter-spacing: -0.01em;
  }

  header p {
    margin: 3px 0 0;
    color: var(--muted);
    font-size: 12px;
  }

  .icon {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 50%;
    color: var(--muted);
  }

  .icon:hover {
    color: var(--text);
    background: var(--hover);
  }

  .empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    color: var(--muted);
    font-size: 13px;
  }

  .empty p {
    margin: 0;
  }

  .viewport {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 6px 8px 16px;
    position: relative;
  }

  .spacer {
    position: relative;
  }

  .row {
    position: absolute;
    left: 0;
    right: 0;
    display: grid;
    grid-template-columns: 16px 36px minmax(0, 1fr) 38px 24px;
    align-items: center;
    gap: 8px;
    height: 52px;
    padding: 0 6px;
    border-radius: 7px;
    color: var(--text);
    cursor: default;
  }

  .row:hover {
    background: var(--hover);
  }

  .row.current {
    background: color-mix(in srgb, var(--accent) 14%, transparent);
  }

  .row.current .title {
    color: var(--accent);
  }

  .row.over {
    box-shadow: inset 0 2px 0 var(--accent);
  }

  .grip {
    display: grid;
    place-items: center;
    color: #5f5f68;
    cursor: grab;
  }

  .cover {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 5px;
    overflow: hidden;
    background: var(--panel-raised);
    color: var(--muted);
  }

  .meta {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }

  .title,
  .artist {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .title {
    font-size: 13px;
  }

  .artist {
    font-size: 11px;
    color: var(--muted);
  }

  .duration {
    color: var(--muted);
    font-size: 11px;
    font-variant-numeric: tabular-nums;
    text-align: right;
  }

  .remove {
    display: none;
    place-items: center;
    color: var(--muted);
  }

  .row:hover .remove {
    display: grid;
  }

  .remove:hover {
    color: var(--text);
  }
</style>
