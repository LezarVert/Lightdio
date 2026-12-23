<script lang="ts">
  import { Users } from "lucide-svelte";
  import ArtistList from "../lib/components/library/ArtistList.svelte";
  import EmptyState from "../lib/components/common/EmptyState.svelte";
  import Skeleton from "../lib/components/common/Skeleton.svelte";
  import { library } from "../lib/state/library.svelte";
  import { router } from "../lib/state/router.svelte";
  import { openArtist } from "../lib/utils/navigation";
</script>

<div class="page">
  <header class="page-header">
    <div>
      <h1>Artistes</h1>
      <p>
        {library.stats.artists} artistes · {library.stats.albums} albums
      </p>
    </div>
  </header>

  {#if library.loading && library.artists.length === 0}
    <div class="rows">
      {#each Array(10) as _, index (index)}
        <Skeleton height="54px" />
      {/each}
    </div>
  {:else if library.artists.length === 0}
    <EmptyState
      icon={Users}
      title="Aucun artiste"
      description="Ajoutez un dossier de musique : les artistes apparaîtront ici après le scan."
    >
      <button class="btn primary" onclick={() => router.go({ name: "albums" })}>
        Aller aux albums
      </button>
    </EmptyState>
  {:else}
    <ArtistList artists={library.artists} onopen={openArtist} />
  {/if}
</div>

<style>
  .rows {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 0 24px;
  }
</style>
