<script lang="ts">
  import { Users } from "lucide-svelte";
  import ArtistList from "../lib/components/library/ArtistList.svelte";
  import EmptyState from "../lib/components/common/EmptyState.svelte";
  import Skeleton from "../lib/components/common/Skeleton.svelte";
  import SourceBadge from "../lib/components/common/SourceBadge.svelte";
  import * as localApi from "../lib/api/library";
  import * as api from "../lib/api/sources";
  import type { ArtistSummary } from "../lib/api/library";
  import { library } from "../lib/state/library.svelte";
  import { router } from "../lib/state/router.svelte";

  let { id }: { id: number } = $props();

  let artists = $state<ArtistSummary[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let generation = 0;

  let source = $derived(library.sources.find((item) => item.id === id) ?? null);

  async function load(sourceId: number) {
    const current = ++generation;
    loading = true;
    error = null;

    try {
      const result =
        source?.kind === "local"
          ? await localApi.sourceArtists(sourceId)
          : await api.artists(sourceId);
      if (current !== generation) return;
      artists = result;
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

  function message(): string {
    return error ?? "Serveur injoignable.";
  }
</script>

<div class="page">
  <header class="page-header">
    <div>
      <h1>Artistes</h1>
      <p>{source?.label ?? "Serveur"} · {artists.length} artistes</p>
    </div>
    <div class="source-meta">
      <SourceBadge remote={source?.kind === "subsonic"} label={source?.label} />
      {#if source?.kind === "local" && source.rootPath}
        <span class="muted">{source.rootPath}</span>
      {:else if source?.baseUrl}
        <span class="muted">{source.baseUrl}</span>
      {/if}
    </div>
  </header>

  {#if loading && artists.length === 0}
    <div class="rows">
      {#each Array(10) as _, index (index)}
        <Skeleton height="54px" />
      {/each}
    </div>
  {:else if error}
    <EmptyState icon={Users} title="Serveur injoignable" description={message()}>
      <button class="btn primary" onclick={() => void load(id)}>Réessayer</button>
    </EmptyState>
  {:else if artists.length === 0}
    <EmptyState
      icon={Users}
      title="Aucun artiste"
      description={source?.kind === "local"
        ? "Ce dossier ne contient aucun artiste indexé."
        : "Ce serveur ne renvoie aucun artiste pour le moment."}
    />
  {:else}
    <ArtistList
      {artists}
      onopen={(artist) =>
        router.go({ name: "source-artist", sourceId: id, id: artist.id })}
    />
  {/if}
</div>

<style>
  .source-meta {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }

  .rows {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 0 24px;
  }
</style>
