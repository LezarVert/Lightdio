<script lang="ts">
  import { ChevronRight } from "lucide-svelte";
  import type { ArtistSummary } from "../../api/library";
  import SourceBadge from "../common/SourceBadge.svelte";

  let {
    artists,
    onopen,
  }: { artists: ArtistSummary[]; onopen: (artist: ArtistSummary) => void } = $props();

  const rowHeight = 60;
  const overscan = 8;

  let container = $state<HTMLDivElement | null>(null);
  let height = $state(0);
  let scrollTop = $state(0);

  let start = $derived(Math.max(0, Math.floor(scrollTop / rowHeight) - overscan));
  let end = $derived(Math.min(artists.length, Math.ceil((scrollTop + height) / rowHeight) + overscan));
  let rows = $derived(artists.slice(start, end));

  $effect(() => {
    const element = container;
    if (!element) return;

    const measure = () => (height = element.clientHeight);
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    measure();

    return () => observer.disconnect();
  });

  function initials(name: string): string {
    return name
      .split(/\s+/)
      .filter(Boolean)
      .slice(0, 2)
      .map((part) => part[0]?.toUpperCase() ?? "")
      .join("");
  }
</script>

<div class="viewport" bind:this={container} onscroll={(event) => (scrollTop = event.currentTarget.scrollTop)}>
  {#if artists.length === 0}
    <p class="empty">Aucun artiste.</p>
  {:else}
    <div class="spacer" style:height="{artists.length * rowHeight}px">
      {#each rows as artist, offset (`${artist.sourceId ?? "local"}:${artist.id}`)}
        <button
          class="row"
          style:top="{(start + offset) * rowHeight}px"
          onclick={() => onopen(artist)}
        >
          <span class="avatar">{initials(artist.name)}</span>
          <span class="meta">
            <span class="name">{artist.name}</span>
            <span class="counts">
              <span>
                {artist.albumCount} album{artist.albumCount > 1 ? "s" : ""}
                {#if artist.trackCount > 0}
                  · {artist.trackCount} titre{artist.trackCount > 1 ? "s" : ""}
                {/if}
              </span>
              <SourceBadge remote={artist.remote} />
            </span>
          </span>
          <ChevronRight size={16} />
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .viewport {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 0 24px 32px;
    position: relative;
  }

  .spacer {
    position: relative;
  }

  .row {
    position: absolute;
    left: 0;
    right: 0;
    display: flex;
    align-items: center;
    gap: 14px;
    height: 54px;
    padding: 0 12px;
    border-radius: 8px;
    color: var(--muted);
    text-align: left;
    transition: background 120ms ease;
  }

  .row:hover {
    background: var(--hover);
  }

  .avatar {
    display: grid;
    place-items: center;
    width: 38px;
    height: 38px;
    flex-shrink: 0;
    border-radius: 50%;
    background: var(--panel-raised);
    color: var(--text);
    font-size: 12px;
    font-weight: 650;
  }

  .meta {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    flex: 1;
  }

  .name {
    color: var(--text);
    font-size: 13px;
    font-weight: 550;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .counts {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
  }

  .empty {
    color: var(--muted);
    padding: 40px 0;
  }
</style>
