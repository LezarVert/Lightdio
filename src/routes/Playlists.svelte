<script lang="ts">
  import { ListMusic, Plus, Trash2 } from "lucide-svelte";
  import EmptyState from "../lib/components/common/EmptyState.svelte";
  import { playlists } from "../lib/state/playlists.svelte";
  import { router } from "../lib/state/router.svelte";
  import { formatDuration } from "../lib/utils/format";

  let name = $state("");
  let creating = $state(false);

  $effect(() => {
    void playlists.load();
  });

  async function create(event: SubmitEvent) {
    event.preventDefault();
    const value = name.trim();
    if (!value || creating) return;

    creating = true;
    try {
      const playlist = await playlists.create(value);
      if (playlist) {
        name = "";
        router.go({ name: "playlist", id: playlist.id });
      }
    } finally {
      creating = false;
    }
  }

  async function remove(id: string, label: string) {
    if (!window.confirm(`Supprimer la playlist « ${label} » ?`)) return;
    await playlists.remove(id);
  }
</script>

<div class="page">
  <header class="page-header">
    <div>
      <h1>Playlists</h1>
      <p>{playlists.items.length} playlist{playlists.items.length > 1 ? "s" : ""}</p>
    </div>
  </header>

  <div class="page-scroll">
    <form class="create" onsubmit={create}>
      <input
        bind:value={name}
        placeholder="Nom de la nouvelle playlist"
        aria-label="Nom de la nouvelle playlist"
        autocomplete="off"
        required
      />
      <button class="btn primary" type="submit" disabled={creating || !name.trim()}>
        <Plus size={15} />
        Créer
      </button>
    </form>

    {#if playlists.items.length === 0}
      <EmptyState
        icon={ListMusic}
        title="Aucune playlist"
        description="Créez une playlist, puis ajoutez des titres depuis la bibliothèque (clic droit sur un morceau)."
      />
    {:else}
      <ul class="playlists">
        {#each playlists.items as playlist (playlist.id)}
          <li>
            <button
              class="row"
              onclick={() => router.go({ name: "playlist", id: playlist.id })}
            >
              <span class="icon"><ListMusic size={17} /></span>
              <span class="info">
                <span class="name">{playlist.name}</span>
                <span class="meta">
                  {playlist.trackCount} titre{playlist.trackCount > 1 ? "s" : ""}
                  {#if playlist.durationMs > 0}
                    · {formatDuration(playlist.durationMs)}
                  {/if}
                </span>
              </span>
            </button>
            <button
              class="delete"
              aria-label="Supprimer {playlist.name}"
              onclick={() => remove(playlist.id, playlist.name)}
            >
              <Trash2 size={15} />
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
</div>

<style>
  .create {
    display: flex;
    gap: 10px;
    margin-bottom: 18px;
  }

  .create input {
    flex: 1;
    max-width: 420px;
    height: 36px;
    padding: 0 12px;
    border-radius: 8px;
    border: 1px solid var(--border);
    background: var(--panel);
    color: var(--text);
    font: inherit;
    outline: none;
  }

  .create input:focus {
    border-color: var(--accent);
  }

  .playlists {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .playlists li {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    flex: 1;
    min-width: 0;
    padding: 10px 12px;
    border-radius: 8px;
    text-align: left;
    transition: background 120ms ease;
  }

  .row:hover {
    background: var(--panel-raised);
  }

  .icon {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border-radius: 7px;
    background: var(--panel-raised);
    color: var(--muted);
    flex-shrink: 0;
  }

  .info {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .name {
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .meta {
    color: var(--muted);
    font-size: 12px;
  }

  .delete {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 50%;
    color: var(--muted);
    opacity: 0;
    transition:
      opacity 120ms ease,
      color 120ms ease;
  }

  .playlists li:hover .delete {
    opacity: 1;
  }

  .delete:hover {
    color: #f5b5b5;
    background: var(--hover);
  }
</style>
