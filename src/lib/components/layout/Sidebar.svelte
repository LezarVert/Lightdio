<script lang="ts">
  import {
    AudioLines,
    Cloud,
    Disc3,
    Folder,
    FolderPlus,
    Home,
    ListMusic,
    Search,
    Shuffle,
    Users,
  } from "lucide-svelte";
  import { library } from "../../state/library.svelte";
  import { router } from "../../state/router.svelte";
  import { pickDirectory } from "../../utils/picker";

  type IconComponent = typeof Home;
  type NavItem = { id: string; label: string; icon: IconComponent };

  const mainNav: NavItem[] = [
    { id: "home", label: "Accueil", icon: Home },
    { id: "search", label: "Recherche", icon: Search },
  ];

  const collectionNav: NavItem[] = [
    { id: "albums", label: "Albums", icon: Disc3 },
    { id: "random", label: "Aléatoire", icon: Shuffle },
    { id: "artists", label: "Artistes", icon: Users },
    { id: "playlists", label: "Playlists", icon: ListMusic },
  ];

  let { version }: { version: string } = $props();

  let adding = $state(false);

  function isActive(id: string): boolean {
    const name = router.route.name;
    if (id === "albums") return name === "albums" || name === "album";
    if (id === "artists") return name === "artists" || name === "artist";
    return name === id;
  }

  function isSourceActive(id: number): boolean {
    const route = router.route;
    if (route.name === "source") return route.id === id;
    if (route.name === "source-artist" || route.name === "source-album") {
      return route.sourceId === id;
    }
    return false;
  }

  function navigate(id: string) {
    switch (id) {
      case "home":
        router.go({ name: "home" });
        break;
      case "search":
        router.go({ name: "search", query: "" });
        break;
      case "albums":
        router.go({ name: "albums" });
        break;
      case "random":
        router.go({ name: "random" });
        break;
      case "artists":
        router.go({ name: "artists" });
        break;
      case "playlists":
        router.go({ name: "playlists" });
        break;
    }
  }

  async function addFolder() {
    adding = true;
    try {
      const path = await pickDirectory();
      if (path) {
        await library.addRoot(path);
        router.go({ name: "albums" });
      }
    } finally {
      adding = false;
    }
  }
</script>

<aside class="sidebar">
  <div class="brand">
    <span class="mark"><AudioLines size={18} strokeWidth={2.5} /></span>
    <span class="name">Lightdio</span>
  </div>

  <nav aria-label="Navigation principale">
    {#each mainNav as item (item.id)}
      {@const Icon = item.icon}
      <button
        class="nav-item"
        class:active={isActive(item.id)}
        aria-current={isActive(item.id) ? "page" : undefined}
        onclick={() => navigate(item.id)}
      >
        <Icon size={18} />
        <span>{item.label}</span>
      </button>
    {/each}
  </nav>

  <p class="section">Collection</p>
  <nav aria-label="Collection">
    {#each collectionNav as item (item.id)}
      {@const Icon = item.icon}
      <button
        class="nav-item"
        class:active={isActive(item.id)}
        aria-current={isActive(item.id) ? "page" : undefined}
        onclick={() => navigate(item.id)}
      >
        <Icon size={18} />
        <span>{item.label}</span>
      </button>
    {/each}
  </nav>

  <div class="sources">
    <p class="section">Sources</p>
    {#if library.sources.length === 0}
      <p class="no-source">Aucun dossier indexé</p>
    {:else}
      {#each library.sources as source (source.id)}
        {#if source.kind === "subsonic"}
          <button
            class="source"
            class:active={isSourceActive(source.id)}
            aria-current={isSourceActive(source.id) ? "page" : undefined}
            title={source.baseUrl ?? source.label}
            onclick={() => router.go({ name: "source", id: source.id })}
          >
            <Cloud size={14} />
            <span class="source-label">{source.label}</span>
            <span class="source-kind distant">distant</span>
          </button>
        {:else}
          <button
            class="source"
            class:active={isSourceActive(source.id)}
            aria-current={isSourceActive(source.id) ? "page" : undefined}
            title={source.rootPath ?? source.label}
            onclick={() => router.go({ name: "source", id: source.id })}
          >
            <Folder size={14} />
            <span class="source-label">{source.label}</span>
            <span class="source-kind">local</span>
          </button>
        {/if}
      {/each}
    {/if}
    <button class="add-source" disabled={adding} onclick={addFolder}>
      <FolderPlus size={16} />
      <span>{adding ? "Sélection…" : "Ajouter un dossier"}</span>
    </button>
    {#if library.stats.tracks > 0}
      <p class="stats">{library.stats.tracks} titres · {library.stats.albums} albums</p>
    {/if}
  </div>

  <p class="version">{version ? `v${version}` : "—"}</p>
</aside>

<style>
  .sidebar {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 16px 10px 12px;
    background: #070708;
    border-right: 1px solid var(--border);
    overflow-y: auto;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 4px 8px 18px;
  }

  .mark {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 8px;
    background: var(--accent);
    color: var(--accent-contrast);
  }

  .name {
    font-size: 17px;
    font-weight: 650;
    letter-spacing: -0.02em;
  }

  nav {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .nav-item {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    padding: 9px 10px;
    border-radius: 8px;
    color: var(--muted);
    text-align: left;
    transition:
      background 120ms ease,
      color 120ms ease;
  }

  .nav-item:hover {
    color: var(--text);
    background: var(--hover);
  }

  .nav-item.active {
    color: var(--text);
    background: var(--panel-raised);
    font-weight: 550;
  }

  .section {
    margin: 20px 0 6px;
    padding: 0 10px;
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .sources {
    margin-top: auto;
    padding-bottom: 8px;
  }

  .no-source {
    margin: 0;
    padding: 6px 10px;
    color: #6b6b74;
    font-size: 12px;
  }

  .source {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 7px 10px;
    border-radius: 8px;
    text-align: left;
  }

  button.source:hover {
    background: var(--hover);
  }

  button.source.active {
    background: var(--panel-raised);
  }

  button.source.active .source-label {
    color: var(--text);
  }

  button.source {
    color: var(--muted);
  }

  .source-label {
    flex: 1;
    min-width: 0;
    color: var(--muted);
    font-size: 13px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .source-kind {
    flex-shrink: 0;
    padding: 1px 5px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--accent) 13%, transparent);
    color: var(--accent);
    font-size: 9px;
    font-weight: 650;
    letter-spacing: 0.04em;
    text-transform: uppercase;
  }

  .source-kind.distant {
    background: color-mix(in srgb, #7aa2f7 16%, transparent);
    color: #a9c4ff;
  }

  .add-source {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 8px 10px;
    border-radius: 8px;
    color: var(--muted);
    font-size: 13px;
    border: 1px dashed var(--border);
  }

  .add-source:hover:not(:disabled) {
    color: var(--text);
    border-color: var(--muted);
  }

  .add-source:disabled {
    opacity: 0.55;
  }

  .stats {
    margin: 8px 0 0;
    padding: 0 10px;
    color: #6b6b74;
    font-size: 11px;
    font-variant-numeric: tabular-nums;
  }

  .version {
    margin: 0;
    padding: 8px 10px 0;
    border-top: 1px solid var(--border);
    color: #6b6b74;
    font-size: 11px;
    font-variant-numeric: tabular-nums;
  }
</style>
