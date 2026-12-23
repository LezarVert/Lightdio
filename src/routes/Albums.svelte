<script lang="ts">
  import { FolderPlus, RefreshCw } from "lucide-svelte";
  import AlbumGrid from "../lib/components/library/AlbumGrid.svelte";
  import Skeleton from "../lib/components/common/Skeleton.svelte";
  import SourceBadge from "../lib/components/common/SourceBadge.svelte";
  import type { AlbumSort } from "../lib/api/library";
  import { library } from "../lib/state/library.svelte";
  import { openAlbum } from "../lib/utils/navigation";
  import { pickDirectory } from "../lib/utils/picker";

  const sorts: Array<{ id: AlbumSort; label: string }> = [
    { id: "title", label: "Titre" },
    { id: "artist", label: "Artiste" },
    { id: "recent", label: "Récents" },
  ];

  let adding = $state(false);

  let percent = $derived.by(() => {
    const progress = library.progress;
    if (!progress || progress.total === 0) return 0;
    return Math.min(100, Math.round((progress.done / progress.total) * 100));
  });

  async function addFolder() {
    adding = true;
    try {
      const path = await pickDirectory();
      if (path) await library.addRoot(path);
    } finally {
      adding = false;
    }
  }
</script>

<div class="page">
  <header class="page-header">
    <div>
      <div class="title-line">
        <h1>Albums</h1>
        <SourceBadge remote={false} />
      </div>
      <p>
        {library.stats.albums} albums · {library.stats.tracks} titres
      </p>
    </div>

    <div class="toolbar">
      {#if library.scanning}
        <div class="scan" aria-live="polite">
          <span>Scan {percent}%</span>
          <span class="scan-track"><span class="scan-fill" style:width="{percent}%"></span></span>
        </div>
      {/if}

      <div class="segmented" role="group" aria-label="Trier les albums">
        {#each sorts as sort (sort.id)}
          <button
            class:active={library.sort === sort.id}
            aria-pressed={library.sort === sort.id}
            onclick={() => void library.setSort(sort.id)}
          >
            {sort.label}
          </button>
        {/each}
      </div>

      <button class="btn" disabled={library.scanning} onclick={() => void library.rescan()}>
        <RefreshCw size={15} />
        Rescanner
      </button>

      <button class="btn primary" disabled={adding} onclick={addFolder}>
        <FolderPlus size={15} />
        {adding ? "Sélection…" : "Ajouter un dossier"}
      </button>
    </div>
  </header>

  {#if library.loading && library.albums.length === 0}
    <div class="skeleton-grid">
      {#each Array(12) as _, index (index)}
        <div class="skeleton-card">
          <div class="skeleton-cover"><Skeleton height="100%" radius="8px" /></div>
          <Skeleton width="70%" height="13px" />
          <Skeleton width="45%" height="11px" />
        </div>
      {/each}
    </div>
  {:else}
    <AlbumGrid albums={library.albums} onopen={openAlbum} />
  {/if}
</div>

<style>
  .title-line {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .skeleton-cover {
    aspect-ratio: 1;
  }
</style>
