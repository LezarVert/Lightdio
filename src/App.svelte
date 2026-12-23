<script lang="ts">
  import { onMount } from "svelte";
  import EngineMissing from "./lib/components/common/EngineMissing.svelte";
  import ToastStack from "./lib/components/common/ToastStack.svelte";
  import * as engineApi from "./lib/api/engine";
  import PlayerBar from "./lib/components/player/PlayerBar.svelte";
  import QueuePanel from "./lib/components/player/QueuePanel.svelte";
  import Sidebar from "./lib/components/layout/Sidebar.svelte";
  import TopBar from "./lib/components/layout/TopBar.svelte";
  import Onboarding from "./lib/components/onboarding/Onboarding.svelte";
  import { appVersion } from "./lib/api/app";
  import { player } from "./lib/state/player.svelte";
  import { library } from "./lib/state/library.svelte";
  import { router } from "./lib/state/router.svelte";
  import Home from "./routes/Home.svelte";
  import Albums from "./routes/Albums.svelte";
  import Random from "./routes/Random.svelte";
  import AlbumDetail from "./routes/AlbumDetail.svelte";
  import Artists from "./routes/Artists.svelte";
  import ArtistDetail from "./routes/ArtistDetail.svelte";
  import Search from "./routes/Search.svelte";
  import Playlists from "./routes/Playlists.svelte";
  import PlaylistDetail from "./routes/PlaylistDetail.svelte";
  import Settings from "./routes/Settings.svelte";
  import SourceArtists from "./routes/SourceArtists.svelte";
  import SourceArtist from "./routes/SourceArtist.svelte";
  import SourceAlbum from "./routes/SourceAlbum.svelte";

  let version = $state("");
  let route = $derived(router.route);
  let onboarding = $state(false);
  let engineMissing = $state(false);

  function onboardingDone(): boolean {
    try {
      return localStorage.getItem("lightdio.onboarding") === "done";
    } catch {
      return true;
    }
  }

  function finishOnboarding(destination: "home" | "settings") {
    try {
      localStorage.setItem("lightdio.onboarding", "done");
    } catch {
      // Stockage indisponible : l'écran ne reviendra qu'après un redémarrage.
    }
    onboarding = false;
    router.go({ name: destination });
  }

  function isInteractive(target: EventTarget | null): boolean {
    const element = target as HTMLElement | null;
    return Boolean(
      element?.closest(
        "input, textarea, select, button, [contenteditable='true'], [role='slider'], [role='menuitem']",
      ),
    );
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.defaultPrevented || isInteractive(event.target)) return;

    if (event.ctrlKey || event.metaKey) {
      if (event.key === "ArrowRight") {
        event.preventDefault();
        void player.next();
      } else if (event.key === "ArrowLeft") {
        event.preventDefault();
        void player.previous();
      }
      return;
    }
    if (event.altKey) return;

    if (event.key === " ") {
      event.preventDefault();
      void player.toggle();
    } else if (event.key === "ArrowRight") {
      event.preventDefault();
      void player.seek(Math.min(player.positionMs + 5_000, player.durationMs));
    } else if (event.key === "ArrowLeft") {
      event.preventDefault();
      void player.seek(Math.max(player.positionMs - 5_000, 0));
    }
  }

  onMount(async () => {
    try {
      version = await appVersion();
    } catch {
      // Ouvert hors Tauri (navigateur) : la commande n'existe pas.
      version = "web";
    }

    try {
      await player.init();
    } catch {
      // Mode navigateur : pas d'événements backend.
    }

    try {
      await library.init();
      if (library.sources.length === 0 && !onboardingDone()) {
        onboarding = true;
      }
    } catch {
      // Mode navigateur : la bibliothèque n'est pas disponible.
    }

    try {
      const engine = await engineApi.status();
      engineMissing = !engine.available;
    } catch {
      // Mode navigateur : pas de moteur embarqué.
    }
  });
</script>

<svelte:window onkeydown={onKeydown} />

{#if onboarding}
  <Onboarding oncomplete={finishOnboarding} />
{:else}
  <div class="app">
    <Sidebar {version} />

  <main class="content">
    <TopBar />

    {#if route.name === "home"}
      <Home />
    {:else if route.name === "albums"}
      <Albums />
    {:else if route.name === "random"}
      <Random />
    {:else if route.name === "album"}
      <AlbumDetail id={route.id} />
    {:else if route.name === "artists"}
      <Artists />
    {:else if route.name === "artist"}
      <ArtistDetail id={route.id} />
    {:else if route.name === "search"}
      <Search query={route.query} />
    {:else if route.name === "playlists"}
      <Playlists />
    {:else if route.name === "playlist"}
      <PlaylistDetail id={route.id} />
    {:else if route.name === "settings"}
      <Settings />
    {:else if route.name === "source"}
      <SourceArtists id={route.id} />
    {:else if route.name === "source-artist"}
      <SourceArtist sourceId={route.sourceId} id={route.id} />
    {:else if route.name === "source-album"}
      <SourceAlbum sourceId={route.sourceId} id={route.id} />
    {/if}
  </main>

  <div class="player-slot">
    <PlayerBar />
  </div>
  {#if player.queueOpen}
    <QueuePanel />
  {/if}
  </div>
{/if}

{#if !onboarding && engineMissing}
  <EngineMissing
    onready={() => (engineMissing = false)}
    onskip={() => (engineMissing = false)}
  />
{/if}

<ToastStack />

<style>
  .app {
    display: grid;
    grid-template-columns: var(--sidebar-w) minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr) var(--player-h);
    height: 100vh;
  }

  .player-slot {
    grid-column: 1 / -1;
    grid-row: 2;
    min-width: 0;
  }

  .content {
    grid-column: 2;
    grid-row: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
    overflow: hidden;
    background:
      radial-gradient(120% 60% at 50% 0%, #17171b 0%, transparent 60%),
      var(--bg);
  }

  @media (max-width: 720px) {
    .app {
      grid-template-columns: 1fr;
    }

    .content {
      grid-column: 1;
    }
  }
</style>
