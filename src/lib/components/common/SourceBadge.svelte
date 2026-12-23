<script lang="ts">
  import { Cloud, Folder } from "lucide-svelte";

  let {
    remote,
    label = null,
    iconOnly = false,
    overlay = false,
  }: {
    remote: boolean;
    label?: string | null;
    iconOnly?: boolean;
    overlay?: boolean;
  } = $props();

  let title = $derived(
    remote ? `Serveur distant${label ? ` : ${label}` : ""}` : "Bibliothèque locale",
  );
</script>

<span
  class="badge"
  class:remote
  class:icon-only={iconOnly}
  class:overlay
  title={title}
  aria-label={title}
>
  {#if remote}
    <Cloud size={iconOnly ? 14 : 11} />
    {#if !iconOnly}Distant{/if}
  {:else}
    <Folder size={iconOnly ? 14 : 11} />
    {#if !iconOnly}Local{/if}
  {/if}
</span>

<style>
  .badge {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex-shrink: 0;
    padding: 2px 8px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--accent) 14%, transparent);
    color: var(--accent);
    font-size: 10px;
    font-weight: 650;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    white-space: nowrap;
  }

  .badge.remote {
    background: color-mix(in srgb, #7aa2f7 16%, transparent);
    color: #a9c4ff;
  }

  .badge.icon-only {
    display: grid;
    place-items: center;
    padding: 0;
    background: none;
    color: var(--muted);
  }

  .badge.icon-only.remote {
    color: #a9c4ff;
  }

  .badge.icon-only.overlay {
    width: 26px;
    height: 26px;
    border-radius: 50%;
    background: rgba(255, 255, 255, 0.55);
    color: #151519;
    backdrop-filter: blur(4px);
  }
</style>
