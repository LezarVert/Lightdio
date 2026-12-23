<script lang="ts">
  import { AlertTriangle, X } from "lucide-svelte";
  import { library } from "../../state/library.svelte";
  import { player } from "../../state/player.svelte";
  import { playlists } from "../../state/playlists.svelte";

  const DURATION = 8_000;

  $effect(() => {
    const message = library.error;
    if (!message) return;
    const timer = setTimeout(() => {
      if (library.error === message) library.dismissError();
    }, DURATION);
    return () => clearTimeout(timer);
  });

  $effect(() => {
    const message = player.error;
    if (!message) return;
    const timer = setTimeout(() => {
      if (player.error === message) player.dismissError();
    }, DURATION);
    return () => clearTimeout(timer);
  });

  $effect(() => {
    const message = playlists.error;
    if (!message) return;
    const timer = setTimeout(() => {
      if (playlists.error === message) playlists.dismissError();
    }, DURATION);
    return () => clearTimeout(timer);
  });
</script>

<div class="toasts" aria-live="assertive" aria-relevant="additions">
  {#if library.error}
    <div class="toast" role="alert">
      <AlertTriangle size={16} />
      <span>{library.error}</span>
      <button class="close" aria-label="Fermer le message" onclick={() => library.dismissError()}>
        <X size={14} />
      </button>
    </div>
  {/if}

  {#if player.error}
    <div class="toast" role="alert">
      <AlertTriangle size={16} />
      <span>{player.error}</span>
      <button class="close" aria-label="Fermer le message" onclick={() => player.dismissError()}>
        <X size={14} />
      </button>
    </div>
  {/if}

  {#if playlists.error}
    <div class="toast" role="alert">
      <AlertTriangle size={16} />
      <span>{playlists.error}</span>
      <button class="close" aria-label="Fermer le message" onclick={() => playlists.dismissError()}>
        <X size={14} />
      </button>
    </div>
  {/if}
</div>

<style>
  .toasts {
    position: fixed;
    top: calc(var(--topbar-h) + 10px);
    right: 16px;
    z-index: 60;
    display: flex;
    flex-direction: column;
    gap: 8px;
    max-width: min(420px, calc(100vw - 32px));
    pointer-events: none;
  }

  .toast {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 11px 12px;
    border: 1px solid #6b2b2b;
    border-radius: var(--radius);
    background: #2a1414;
    color: #f5b5b5;
    font-size: 13px;
    box-shadow: 0 14px 34px rgba(0, 0, 0, 0.45);
    pointer-events: auto;
    animation: toast-in 160ms ease-out;
  }

  .toast span {
    flex: 1;
    overflow-wrap: anywhere;
  }

  .close {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    flex-shrink: 0;
    border-radius: 50%;
    color: inherit;
    opacity: 0.75;
  }

  .close:hover {
    opacity: 1;
    background: rgba(255, 255, 255, 0.08);
  }

  @keyframes toast-in {
    from {
      opacity: 0;
      transform: translateY(-6px);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .toast {
      animation: none;
    }
  }
</style>
