<script lang="ts">
  import { Music2 } from "lucide-svelte";
  import { cachedArtwork, loadArtwork } from "../../api/artwork-cache";

  let {
    albumId,
    coverKey,
    size = 256,
    alt = "",
  }: { albumId: string; coverKey: string | null; size?: number; alt?: string } = $props();

  let url = $state<string | null>(null);

  $effect(() => {
    const id = albumId;
    const pixels = size;

    if (!coverKey) {
      url = null;
      return;
    }

    const hit = cachedArtwork(id, pixels);
    if (hit) {
      url = hit;
      return;
    }

    // La cellule peut être réutilisée pour un autre album : on ne garde pas
    // l'ancienne pochette pendant le chargement de la nouvelle.
    url = null;

    let cancelled = false;
    loadArtwork(id, coverKey, pixels)
      .then((resolved) => {
        if (!cancelled) url = resolved;
      })
      .catch(() => {
        // Pochette illisible : le placeholder reste affiché.
      });

    return () => {
      cancelled = true;
    };
  });
</script>

<div class="artwork">
  {#if url}
    <img src={url} {alt} loading="lazy" decoding="async" />
  {:else}
    <Music2 size={size >= 512 ? 44 : 20} aria-hidden="true" />
  {/if}
</div>

<style>
  .artwork {
    display: grid;
    place-items: center;
    width: 100%;
    height: 100%;
    background: var(--panel-raised);
    color: var(--muted);
    overflow: hidden;
  }

  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
</style>
