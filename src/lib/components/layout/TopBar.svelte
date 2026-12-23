<script lang="ts">
  import { ChevronLeft, ChevronRight, Search, Settings } from "lucide-svelte";
  import { router } from "../../state/router.svelte";

  let input = $state<HTMLInputElement | null>(null);
  let query = $state("");
  let timer: ReturnType<typeof setTimeout> | null = null;

  $effect(() => {
    const route = router.route;
    if (route.name === "search") {
      if (document.activeElement !== input) query = route.query;
    } else {
      query = "";
    }
  });

  function commitSearch() {
    const value = query.trim();
    if (value.length === 0) {
      if (router.route.name === "search") router.replace({ name: "search", query: "" });
      return;
    }
    router.replace({ name: "search", query: value });
  }

  function onInput(event: Event & { currentTarget: HTMLInputElement }) {
    query = event.currentTarget.value;
    if (timer) clearTimeout(timer);
    timer = setTimeout(() => {
      timer = null;
      commitSearch();
    }, 200);
  }

  function focusSearch() {
    input?.focus();
    input?.select();
  }

  function onWindowKeydown(event: KeyboardEvent) {
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
      event.preventDefault();
      focusSearch();
    }
  }

  function onSearchKeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      query = "";
      commitSearch();
      input?.blur();
    }
  }
</script>

<svelte:window onkeydown={onWindowKeydown} />

<header class="topbar">
  <div class="history">
    <button
      class="icon"
      disabled={!router.canGoBack}
      aria-label="Précédent"
      onclick={() => router.back()}
    >
      <ChevronLeft size={18} />
    </button>
    <button
      class="icon"
      disabled={!router.canGoForward}
      aria-label="Suivant"
      onclick={() => router.forward()}
    >
      <ChevronRight size={18} />
    </button>
  </div>

  <label class="search">
    <Search size={15} />
    <input
      bind:this={input}
      type="search"
      aria-label="Rechercher dans la bibliothèque"
      placeholder="Rechercher (Ctrl+K)"
      value={query}
      oninput={onInput}
      onkeydown={onSearchKeydown}
    />
  </label>

  <button class="icon" aria-label="Réglages" onclick={() => router.go({ name: "settings" })}>
    <Settings size={18} />
  </button>
</header>

<style>
  .topbar {
    display: flex;
    align-items: center;
    gap: 12px;
    height: var(--topbar-h);
    padding: 0 20px;
    flex-shrink: 0;
    z-index: 10;
    background: linear-gradient(to bottom, rgba(10, 10, 11, 0.92), rgba(10, 10, 11, 0.6));
    backdrop-filter: blur(12px);
  }

  .history {
    display: flex;
    gap: 6px;
  }

  .icon {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: 50%;
    background: var(--panel-raised);
    color: var(--muted);
  }

  .icon:disabled {
    opacity: 0.5;
  }

  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    width: min(360px, 100%);
    height: 34px;
    padding: 0 12px;
    border-radius: 999px;
    background: var(--panel-raised);
    border: 1px solid var(--border);
    color: var(--muted);
  }

  .search:focus-within {
    border-color: var(--muted);
  }

  .search input {
    flex: 1;
    min-width: 0;
    border: 0;
    background: transparent;
    color: var(--text);
    font: inherit;
    outline: none;
  }

  .search input::placeholder {
    color: var(--muted);
  }
</style>
