<script lang="ts">
  import AlbumCard from "./AlbumCard.svelte";
  import type { AlbumSummary } from "../../api/library";

  let {
    albums,
    onopen,
  }: { albums: AlbumSummary[]; onopen: (album: AlbumSummary) => void } = $props();

  const gap = 16;
  const minColumn = 168;
  const textBlock = 44; // titre + artiste
  const overscan = 2;

  let container = $state<HTMLDivElement | null>(null);
  let width = $state(0);
  let height = $state(0);
  let scrollTop = $state(0);

  let columns = $derived(Math.max(1, Math.floor((width + gap) / (minColumn + gap))));
  let cellWidth = $derived(Math.max(120, (width - gap * (columns - 1)) / columns));
  let rowHeight = $derived(cellWidth + textBlock + gap);
  let totalRows = $derived(Math.ceil(albums.length / columns));
  let totalHeight = $derived(Math.max(0, totalRows * rowHeight - gap));

  let startRow = $derived(Math.max(0, Math.floor(scrollTop / rowHeight) - overscan));
  let endRow = $derived(
    Math.min(totalRows, Math.ceil((scrollTop + height) / rowHeight) + overscan),
  );

  let cells = $derived.by(() => {
    if (width === 0) return [];
    const start = startRow * columns;
    const end = Math.min(albums.length, endRow * columns);

    return albums.slice(start, end).map((album, offset) => {
      const index = start + offset;
      return {
        album,
        top: Math.floor(index / columns) * rowHeight,
        left: (index % columns) * (cellWidth + gap),
      };
    });
  });

  $effect(() => {
    const element = container;
    if (!element) return;

    const measure = () => {
      // `clientWidth` inclut le padding : le retirer évite une dernière
      // colonne qui dépasse de quelques pixels et une barre horizontale.
      const style = getComputedStyle(element);
      width =
        element.clientWidth -
        (parseFloat(style.paddingLeft) || 0) -
        (parseFloat(style.paddingRight) || 0);
      height =
        element.clientHeight -
        (parseFloat(style.paddingTop) || 0) -
        (parseFloat(style.paddingBottom) || 0);
    };

    const observer = new ResizeObserver(measure);
    observer.observe(element);
    measure();

    return () => observer.disconnect();
  });

  function handleScroll(event: Event & { currentTarget: HTMLDivElement }) {
    scrollTop = event.currentTarget.scrollTop;
  }
</script>

<div class="viewport" bind:this={container} onscroll={handleScroll}>
  {#if albums.length === 0}
    <p class="empty">Aucun album.</p>
  {:else}
    <div class="spacer" style:height="{totalHeight}px">
      {#each cells as cell, slot (slot)}
        <div
          class="cell"
          style:transform="translate3d({cell.left}px, {cell.top}px, 0)"
          style:width="{cellWidth}px"
        >
          <AlbumCard album={cell.album} {onopen} />
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .viewport {
    flex: 1;
    min-height: 0;
    overflow-x: hidden;
    overflow-y: auto;
    padding: 0 24px 32px;
    position: relative;
  }

  .spacer {
    position: relative;
  }

  .cell {
    position: absolute;
    top: 0;
    left: 0;
    contain: layout paint;
  }

  .empty {
    color: var(--muted);
    padding: 40px 0;
  }
</style>
